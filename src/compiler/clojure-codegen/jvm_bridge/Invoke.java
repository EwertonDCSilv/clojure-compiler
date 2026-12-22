// Generic member access for natively compiled Clojure (ADR-0024 amendment,
// #459).
//
// The native runtime defines this class in the system class loader through JNI
// DefineClass and calls only its static methods. It depends on the JDK alone, so
// using it never loads clojure.core in the JVM. Overload selection follows the
// rules clojure.lang.Reflector applies to reflective calls: filter by arity, a
// single candidate is used as is, otherwise the most specific candidate whose
// parameters accept the runtime argument classes wins (Compiler.subsumes), and
// arguments are coerced as Reflector.boxArg does. When no candidate is the most
// specific, the one exact for every argument wins, as Compiler.getMatchingParams
// prefers; otherwise the call is ambiguous and fails before any member runs
// (ADR-0020 §3, #598). The choice does not depend on getMethods() order.
package cljn.bridge;

import java.lang.reflect.Array;
import java.lang.reflect.Constructor;
import java.beans.Introspector;
import java.beans.PropertyDescriptor;
import java.lang.reflect.Executable;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Iterator;
import java.util.List;
import java.util.Map;
import java.util.RandomAccess;
import java.util.Set;

public final class Invoke {
    private Invoke() {}

    /**
     * Class name, member and sorted candidate signatures of the last ambiguous
     * call, or null. The bridge is single-threaded (ADR-0023).
     */
    private static String[] ambiguity;

    /** The ambiguity recorded by the last failed call, cleared; null when none. */
    public static String[] takeAmbiguity() {
        String[] recorded = ambiguity;
        ambiguity = null;
        return recorded;
    }

    /** `(Foo. args...)`: a new instance of class `cls`. */
    public static Object construct(String cls, Object[] args) throws Throwable {
        Class<?> c = Class.forName(cls);
        List<Executable> candidates = new ArrayList<>();
        for (Constructor<?> k : c.getConstructors()) {
            if (k.getParameterCount() == args.length) candidates.add(k);
        }
        Constructor<?> k = (Constructor<?>) select(candidates, args, c, "new");
        if (k == null) {
            throw new IllegalArgumentException("No matching ctor found for " + c);
        }
        try {
            return k.newInstance(coerce(k.getParameterTypes(), args));
        } catch (InvocationTargetException e) {
            throw e.getCause();
        }
    }

    /** `(.name target args...)`: instance method `name` of `target`. */
    public static Object call(Object target, String name, Object[] args) throws Throwable {
        if (target == null) {
            throw new NullPointerException("Cannot invoke \"" + name + "\" on nil");
        }
        return invoke(target.getClass(), target, name, args);
    }

    /** `(Foo/name args...)`: static method `name` of class `cls`. */
    public static Object callStatic(String cls, String name, Object[] args) throws Throwable {
        return invoke(Class.forName(cls), null, name, args);
    }

    /** `Foo/NAME`: the value of public static field `name` of class `cls`. */
    public static Object field(String cls, String name) throws Throwable {
        return Class.forName(cls).getField(name).get(null);
    }

    /** `(instance? Foo x)`. */
    public static boolean isInstance(String cls, Object x) throws Throwable {
        return Class.forName(cls).isInstance(x);
    }

    /** The `str` text of `x`, or its `#object[...]` form when `readably`. */
    public static String printForm(Object x, boolean readably) {
        String text = String.valueOf(x);
        if (!readably) return text;
        return "#object[" + x.getClass().getName() + " 0x"
            + Integer.toHexString(System.identityHashCode(x)) + " \"" + text + "\"]";
    }

    /** Results of {@link #collection}: `coll` has no matching interface, or
     *  `key` is absent. The bridge compares them by identity. */
    public static final Object UNSUPPORTED = new Object();
    public static final Object MISSING = new Object();

    /** Operations of {@link #collection}. ABI: java_collection in the runtime. */
    private static final int COUNT = 0, GET = 1, NTH = 2, CONTAINS = 3, EMPTY = 4;

    /**
     * `count`, `get`, `nth`, `contains?` or `empty?` (`op`) of `coll` with key
     * or index `key`, by the rules of clojure.lang.RT (#600): `get` reads only a
     * Map, or a String or array by index; `nth` needs a CharSequence, an array,
     * a RandomAccess list or a Map.Entry; `contains?` a Map, a Set, or a String
     * or array by index. Returns MISSING for an absent key or index and
     * UNSUPPORTED when `coll` has no matching interface.
     */
    public static Object collection(int op, Object coll, Object key) {
        switch (op) {
            case COUNT: return size(coll);
            case EMPTY: {
                Object n = size(coll);
                if (n == UNSUPPORTED && coll instanceof Iterable) {
                    return !((Iterable<?>) coll).iterator().hasNext();
                }
                return n == UNSUPPORTED ? n : (Object) ((Integer) n == 0);
            }
            case GET: return get(coll, key);
            case NTH: return nth(coll, key);
            default: return contains(coll, key);
        }
    }

    private static Object size(Object c) {
        if (c instanceof Collection) return ((Collection<?>) c).size();
        if (c instanceof Map) return ((Map<?, ?>) c).size();
        if (c instanceof CharSequence) return ((CharSequence) c).length();
        if (c.getClass().isArray()) return Array.getLength(c);
        return UNSUPPORTED;
    }

    /** Whether `key` indexes a String or an array, as RT.getFrom and RT.contains test. */
    private static boolean indexed(Object c, Object key) {
        return key instanceof Number && (c instanceof String || c.getClass().isArray());
    }

    private static Object get(Object c, Object key) {
        if (c instanceof Map) {
            Map<?, ?> m = (Map<?, ?>) c;
            return m.containsKey(key) ? m.get(key) : MISSING;
        }
        return indexed(c, key) ? nth(c, key) : MISSING;
    }

    private static Object nth(Object c, Object key) {
        int n = ((Number) key).intValue();
        Object count = c instanceof Map.Entry ? (Object) 2 : size(c);
        if (!(c instanceof CharSequence || c.getClass().isArray() || c instanceof RandomAccess
                || c instanceof Map.Entry) || count == UNSUPPORTED) {
            return UNSUPPORTED;
        }
        if (n < 0 || n >= (Integer) count) return MISSING;
        if (c instanceof CharSequence) return ((CharSequence) c).charAt(n);
        if (c instanceof Map.Entry) {
            Map.Entry<?, ?> e = (Map.Entry<?, ?>) c;
            return n == 0 ? e.getKey() : e.getValue();
        }
        return c instanceof List ? ((List<?>) c).get(n) : Array.get(c, n);
    }

    private static Object contains(Object c, Object key) {
        if (c instanceof Map) return ((Map<?, ?>) c).containsKey(key);
        if (c instanceof Set) return ((Set<?>) c).contains(key);
        if (indexed(c, key)) {
            int n = ((Number) key).intValue();
            return n >= 0 && n < (Integer) size(c);
        }
        return UNSUPPORTED;
    }

    /**
     * The first `limit` items of `coll` (all when `limit` is negative), for
     * the sequence functions (#599): the elements of an Iterable in iteration
     * order or of an array (#597), or the keys and values of a Map's entries,
     * alternating. Null when `coll` is none of them.
     */
    public static Object[] items(Object coll, int limit) {
        int max = limit < 0 ? Integer.MAX_VALUE : limit;
        ArrayList<Object> out = new ArrayList<>();
        if (coll instanceof Map) {
            Iterator<? extends Map.Entry<?, ?>> it = ((Map<?, ?>) coll).entrySet().iterator();
            for (int n = 0; n < max && it.hasNext(); n++) {
                Map.Entry<?, ?> e = it.next();
                out.add(e.getKey());
                out.add(e.getValue());
            }
            return out.toArray();
        }
        if (coll.getClass().isArray()) {
            int n = Math.min(max, Array.getLength(coll));
            for (int i = 0; i < n; i++) out.add(Array.get(coll, i));
            return out.toArray();
        }
        if (!(coll instanceof Iterable)) return null;
        Iterator<?> it = ((Iterable<?>) coll).iterator();
        for (int n = 0; n < max && it.hasNext(); n++) {
            out.add(it.next());
        }
        return out.toArray();
    }

    /**
     * `aset` on a Java array (#597): stores `v` at index `i` of `a`, coerced to
     * a primitive component type as Reflector.boxArg does (a Long into an
     * int[]). Array.set throws IllegalArgumentException for a non-array or a
     * mismatched element, and ArrayIndexOutOfBoundsException out of range.
     */
    public static void arraySet(Object a, int i, Object v) {
        Class<?> c = a.getClass().getComponentType();
        Array.set(a, i, c != null && c.isPrimitive() ? coerceOne(c, v) : v);
    }

    /**
     * `make-array`, `into-array` with a type and `to-array` (#597): a new array
     * of `n` items whose component is the Class `type`, or the class named by
     * the String `type`: a binary name or a primitive name such as "int".
     */
    public static Object newArray(Object type, int n) throws ClassNotFoundException {
        Class<?> c = type instanceof Class ? (Class<?>) type : classNamed((String) type);
        return Array.newInstance(c, n);
    }

    /** `(into-array items)` (#597): a new array of `n` items of the class of
     *  `first`, the first item, or of Object when it is nil, as RT.seqToTypedArray. */
    public static Object newArrayLike(Object first, int n) {
        return Array.newInstance(first == null ? Object.class : first.getClass(), n);
    }

    /** The class a native class name symbol passes to Java as (#604): by
     *  binary or primitive name, or null when no class has that name. */
    public static Class<?> classFor(String name) {
        try {
            return classNamed(name);
        } catch (ClassNotFoundException | LinkageError e) {
            return null;
        }
    }

    private static Class<?> classNamed(String name) throws ClassNotFoundException {
        switch (name) {
            case "boolean": return boolean.class;
            case "byte": return byte.class;
            case "char": return char.class;
            case "short": return short.class;
            case "int": return int.class;
            case "long": return long.class;
            case "float": return float.class;
            case "double": return double.class;
            default: return Class.forName(name);
        }
    }

    /** Numeric categories of clojure.lang.Numbers: numbers of different
     *  categories are never `=`. */
    private static final int INTEGER = 0, FLOATING = 1, DECIMAL = 2, OTHER = 3;

    private static int category(Number n) {
        if (n instanceof Long || n instanceof Integer || n instanceof Short || n instanceof Byte
                || n instanceof BigInteger) return INTEGER;
        if (n instanceof Double || n instanceof Float) return FLOATING;
        return n instanceof BigDecimal ? DECIMAL : OTHER;
    }

    private static BigInteger integer(Number n) {
        return n instanceof BigInteger ? (BigInteger) n : BigInteger.valueOf(n.longValue());
    }

    private static BigDecimal decimal(Number n) {
        if (n instanceof BigDecimal) return (BigDecimal) n;
        return n instanceof BigInteger ? new BigDecimal((BigInteger) n) : BigDecimal.valueOf(n.longValue());
    }

    private static int compareNumbers(Number a, Number b) {
        int ca = category(a), cb = category(b);
        if (ca == FLOATING || cb == FLOATING) {
            double x = a.doubleValue(), y = b.doubleValue();
            return x < y ? -1 : x > y ? 1 : 0;
        }
        if (ca == DECIMAL || cb == DECIMAL) return decimal(a).compareTo(decimal(b));
        return integer(a).compareTo(integer(b));
    }

    /**
     * `=` of two Java objects, or of one and a copied native value (#601), as
     * clojure.lang.Util.equiv: numbers of one category compare by value, so a
     * BigInteger 5 equals a Long 5 and a BigDecimal ignores its scale; numbers
     * of different categories differ; other objects use equals.
     */
    public static boolean equiv(Object a, Object b) {
        if (a instanceof Number && b instanceof Number) {
            int c = category((Number) a);
            if (c == OTHER || category((Number) b) == OTHER) return a.equals(b);
            return c == category((Number) b) && compareNumbers((Number) a, (Number) b) == 0;
        }
        return a == null ? b == null : a.equals(b);
    }

    /**
     * `compare` (#601), as clojure.lang.Util.compare: nil first, numbers by
     * value across categories, other objects by Comparable.compareTo. A
     * non-Comparable `a` throws ClassCastException, as on the JVM.
     */
    @SuppressWarnings("unchecked")
    public static int compare(Object a, Object b) {
        if (a == b) return 0;
        if (a == null) return -1;
        if (b == null) return 1;
        if (a instanceof Number && b instanceof Number) return compareNumbers((Number) a, (Number) b);
        return ((Comparable<Object>) a).compareTo(b);
    }

    /** The value of an integer-category number that fits a long, which the
     *  runtime hashes as the equal native integer when it fits a fixnum; null
     *  for anything else (#601). */
    public static Long integerKey(Object x) {
        if (!(x instanceof Number) || category((Number) x) != INTEGER) return null;
        BigInteger b = integer((Number) x);
        return b.bitLength() < 64 ? b.longValue() : null;
    }

    /** A hash of `x` consistent with {@link #equiv}: integers by value, a
     *  BigDecimal without its trailing zeros, anything else by hashCode. */
    public static int hasheq(Object x) {
        if (x instanceof BigDecimal) {
            BigDecimal d = (BigDecimal) x;
            return d.signum() == 0 ? 0 : d.stripTrailingZeros().hashCode();
        }
        Long n = integerKey(x);
        if (n != null) return Long.hashCode(n);
        return x.hashCode();
    }

    /** The binary name of `c`, the native symbol a Class result becomes (#604). */
    public static String nameOf(Class<?> c) {
        return c.getName();
    }

    /** The binary name of the class of `x`, for `:jvm-unsupported-operation`. */
    public static String className(Object x) {
        return x.getClass().getName();
    }

    private static Object invoke(Class<?> c, Object target, String name, Object[] args)
            throws Throwable {
        if (name.startsWith("-") && args.length <= 1) {
            return fieldAccess(c, target, name.substring(1), args);
        }
        boolean wantStatic = target == null;
        List<Executable> candidates = new ArrayList<>();
        for (Method m : c.getMethods()) {
            if (m.getName().equals(name) && m.getParameterCount() == args.length
                    && Modifier.isStatic(m.getModifiers()) == wantStatic) {
                candidates.add(m);
            }
        }
        Method m = (Method) select(candidates, args, c, name);
        if (m == null && args.length == 0 && candidates.isEmpty()
                && fieldOf(c, name, wantStatic) != null) {
            return fieldAccess(c, target, name, args); // Reflector's fallback (#603)
        }
        if (m == null) {
            throw new IllegalArgumentException("No matching method " + name + " found taking "
                + args.length + " args for class " + c.getName());
        }
        m = publicBase(c, m);
        try {
            return m.invoke(target, coerce(m.getParameterTypes(), args));
        } catch (InvocationTargetException e) {
            throw e.getCause();
        }
    }

    /** Public field `name` of `c`, static or not as `wantStatic`, or null. */
    private static Field fieldOf(Class<?> c, String name, boolean wantStatic) {
        try {
            Field f = c.getField(name);
            return Modifier.isStatic(f.getModifiers()) == wantStatic ? f : null;
        } catch (NoSuchFieldException e) {
            return null;
        }
    }

    /**
     * Public field `name` of `c` (#603): its value when `args` is empty, as
     * `(.-name target)` reads it, or else stores `args[0]`, coerced to a
     * primitive field type, as `set!` does, and returns it. `target` is null
     * for a static field. A missing field throws IllegalArgumentException with
     * Reflector's message; a final field throws IllegalAccessException.
     */
    private static Object fieldAccess(Class<?> c, Object target, String name, Object[] args)
            throws IllegalAccessException {
        Field f = fieldOf(c, name, target == null);
        if (f == null) {
            throw new IllegalArgumentException("No matching field found: " + name
                + " for class " + c.getName());
        }
        if (args.length == 0) return f.get(target);
        Class<?> type = f.getType();
        f.set(target, type.isPrimitive() ? coerceOne(type, args[0]) : args[0]);
        return args[0];
    }

    /**
     * `bean` of `x` (#603): its readable JavaBean properties, by
     * java.beans.Introspector as clojure.core/bean, as alternating names and
     * values. Every getter runs now; the JVM's bean map calls them lazily.
     */
    public static Object[] bean(Object x) throws Throwable {
        ArrayList<Object> out = new ArrayList<>();
        for (PropertyDescriptor p : Introspector.getBeanInfo(x.getClass()).getPropertyDescriptors()) {
            Method read = p.getReadMethod();
            if (read == null || read.getParameterCount() != 0) continue;
            out.add(p.getName());
            try {
                out.add(publicBase(x.getClass(), read).invoke(x));
            } catch (InvocationTargetException e) {
                throw e.getCause();
            }
        }
        return out.toArray();
    }

    /**
     * `m` as declared by a public class or interface, as Reflector does. The
     * search starts at the receiver class `c`, whose interfaces may be the only
     * public declarations (a JDK iterator class is package-private, #595), then
     * falls back to the declaring class. It never calls setAccessible.
     */
    private static Method publicBase(Class<?> c, Method m) {
        if (Modifier.isPublic(m.getDeclaringClass().getModifiers())) return m;
        Method found = publicAbove(c, m);
        if (found == null) found = publicAbove(m.getDeclaringClass(), m);
        return found != null ? found : m;
    }

    /** The public declaration of `m` in `start`, its superclasses or their interfaces. */
    private static Method publicAbove(Class<?> start, Method m) {
        for (Class<?> c = start; c != null; c = c.getSuperclass()) {
            Method found = publicIn(c, m);
            if (found == null) found = publicInInterfaces(c, m);
            if (found != null) return found;
        }
        return null;
    }

    /** The public declaration of `m` in an interface of `c`, searched depth first. */
    private static Method publicInInterfaces(Class<?> c, Method m) {
        for (Class<?> i : c.getInterfaces()) {
            Method found = publicIn(i, m);
            if (found == null) found = publicInInterfaces(i, m);
            if (found != null) return found;
        }
        return null;
    }

    private static Method publicIn(Class<?> c, Method m) {
        if (!Modifier.isPublic(c.getModifiers())) return null;
        try {
            return c.getMethod(m.getName(), m.getParameterTypes());
        } catch (NoSuchMethodException e) {
            return null;
        }
    }

    /**
     * The candidate to call, or null when none accepts `args`. Throws, after
     * recording the ambiguity, when no congruent candidate is the most specific
     * and none is exact for every argument.
     */
    private static Executable select(List<Executable> candidates, Object[] args,
                                     Class<?> owner, String member) {
        if (candidates.size() == 1) return candidates.get(0);
        List<Executable> congruent = new ArrayList<>();
        for (Executable e : candidates) {
            if (congruent(e.getParameterTypes(), args)) congruent.add(e);
        }
        Executable best = mostSpecific(congruent);
        if (best != null || congruent.isEmpty()) return best;
        Executable exact = exactFor(congruent, args);
        if (exact != null) return exact;
        throw ambiguous(owner, member, congruent);
    }

    /**
     * The congruent candidate whose parameters subsume every other's, or null.
     * Among identical parameter lists (bridge methods) the narrower return wins.
     */
    private static Executable mostSpecific(List<Executable> congruent) {
        Executable best = null;
        for (Executable e : congruent) {
            if (best == null || subsumes(e.getParameterTypes(), best.getParameterTypes())
                    || sameParams(e, best) && narrowerReturn(e, best)) {
                best = e;
            }
        }
        for (Executable e : congruent) {
            if (!sameParams(e, best) && !subsumes(best.getParameterTypes(), e.getParameterTypes())) {
                return null;
            }
        }
        return best;
    }

    /** The only candidate exact for every argument (a Long for long), or null. */
    private static Executable exactFor(List<Executable> congruent, Object[] args) {
        Executable found = null;
        for (Executable e : congruent) {
            if (!exact(e.getParameterTypes(), args)) continue;
            if (found != null && !sameParams(e, found)) return null;
            if (found == null || narrowerReturn(e, found)) found = e;
        }
        return found;
    }

    private static boolean exact(Class<?>[] params, Object[] args) {
        for (int i = 0; i < params.length; i++) {
            if (args[i] == null || box(params[i]) != args[i].getClass()) return false;
        }
        return true;
    }

    private static Class<?> box(Class<?> c) {
        if (!c.isPrimitive()) return c;
        if (c == long.class) return Long.class;
        if (c == int.class) return Integer.class;
        if (c == double.class) return Double.class;
        if (c == float.class) return Float.class;
        if (c == boolean.class) return Boolean.class;
        if (c == char.class) return Character.class;
        if (c == short.class) return Short.class;
        if (c == byte.class) return Byte.class;
        return Void.class;
    }

    private static boolean sameParams(Executable a, Executable b) {
        return Arrays.equals(a.getParameterTypes(), b.getParameterTypes());
    }

    private static boolean narrowerReturn(Executable a, Executable b) {
        if (!(a instanceof Method) || !(b instanceof Method)) return false;
        Class<?> ra = ((Method) a).getReturnType();
        Class<?> rb = ((Method) b).getReturnType();
        return ra != rb && rb.isAssignableFrom(ra);
    }

    /**
     * Record and return the ambiguity of `member` of `owner`: its candidates
     * that no other subsumes, as sorted `member(param, ...)` signatures.
     */
    private static IllegalArgumentException ambiguous(Class<?> owner, String member,
                                                      List<Executable> congruent) {
        List<String> signatures = new ArrayList<>();
        for (Executable e : congruent) {
            boolean dominated = false;
            for (Executable other : congruent) {
                if (!sameParams(e, other) && subsumes(other.getParameterTypes(), e.getParameterTypes())) {
                    dominated = true;
                }
            }
            String signature = signature(member, e.getParameterTypes());
            if (!dominated && !signatures.contains(signature)) signatures.add(signature);
        }
        signatures.sort(null);
        List<String> recorded = new ArrayList<>();
        recorded.add(owner.getName());
        recorded.add(member);
        recorded.addAll(signatures);
        ambiguity = recorded.toArray(new String[0]);
        return new IllegalArgumentException("More than one matching method found: " + member);
    }

    private static String signature(String member, Class<?>[] params) {
        StringBuilder out = new StringBuilder(member).append('(');
        for (int i = 0; i < params.length; i++) {
            if (i > 0) out.append(", ");
            out.append(params[i].getTypeName());
        }
        return out.append(')').toString();
    }

    private static boolean congruent(Class<?>[] params, Object[] args) {
        for (int i = 0; i < params.length; i++) {
            Class<?> arg = args[i] == null ? null : args[i].getClass();
            if (!accepts(params[i], arg)) return false;
        }
        return true;
    }

    private static boolean subsumes(Class<?>[] c1, Class<?>[] c2) {
        boolean better = false;
        for (int i = 0; i < c1.length; i++) {
            if (c1[i] != c2[i]) {
                if (!c1[i].isPrimitive() && c2[i].isPrimitive() || c2[i].isAssignableFrom(c1[i])) {
                    better = true;
                } else {
                    return false;
                }
            }
        }
        return better;
    }

    // Reflector.paramArgTypeMatch.
    private static boolean accepts(Class<?> param, Class<?> arg) {
        if (arg == null) return !param.isPrimitive();
        if (param == arg || param.isAssignableFrom(arg)) return true;
        if (param == int.class) {
            return arg == Integer.class || arg == long.class || arg == Long.class
                || arg == short.class || arg == byte.class;
        }
        if (param == float.class) return arg == Float.class || arg == double.class;
        if (param == double.class) return arg == Double.class || arg == float.class;
        if (param == long.class) {
            return arg == Long.class || arg == int.class || arg == short.class
                || arg == byte.class;
        }
        if (param == char.class) return arg == Character.class;
        if (param == short.class) return arg == Short.class;
        if (param == byte.class) return arg == Byte.class;
        if (param == boolean.class) return arg == Boolean.class;
        return false;
    }

    // Reflector.boxArgs.
    private static Object[] coerce(Class<?>[] params, Object[] args) {
        Object[] out = new Object[args.length];
        for (int i = 0; i < args.length; i++) out[i] = coerceOne(params[i], args[i]);
        return out;
    }

    private static Object coerceOne(Class<?> param, Object arg) {
        if (!param.isPrimitive()) return param.cast(arg);
        if (param == boolean.class) return Boolean.class.cast(arg);
        if (param == char.class) return Character.class.cast(arg);
        if (arg instanceof Number) {
            Number n = (Number) arg;
            if (param == int.class) return n.intValue();
            if (param == float.class) return n.floatValue();
            if (param == double.class) return n.doubleValue();
            if (param == long.class) return n.longValue();
            if (param == short.class) return n.shortValue();
            if (param == byte.class) return n.byteValue();
        }
        throw new IllegalArgumentException("Unexpected param type, expected: " + param
            + ", given: " + (arg == null ? "nil" : arg.getClass().getName()));
    }
}
