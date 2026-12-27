;; core.clj: the part of the bootstrap clojure.core written in the interpreted
;; dialect. See specs/STANDARD_LIBRARY_SCOPE.md (category C) and ADR-0005.
;; The definitions use only Rust primitives and special forms. They are eager
;; and recursive; lazy sequences are planned (phase 6+).

(ns clojure.core)

;; Rust natives and special forms of the interpreter that the definitions
;; below call. The declaration names them for clj-kondo; it defines nothing,
;; so each name keeps the native or form (protocol helpers #1224 and #1267,
;; references #1237, lazy seqs #1198, queues #1247, transients #1360, EDN
;; tags and writers #1357 and #1358). `throw-cast-error` is the compiled
;; core's cast hook, loaded on first use.
(declare read-line-from __class-depth __class-name __instance-of? __implements? __compare-and-set!
         __cljn-multi-isa-key
         __delay-thunk __deref __future __pending-promise? __realize! __reset! __watches
         __cljn-lazy-non-empty __cljn-host-object-class __cljn-queue-pop
         __cljn-host-object __cljn-host-object-slot __cljn-host-object-set!
         __cljn-print-dup-default __agent-sends
         throw-cast-error __cljn-read-edn-tagged string-writer writer->string
         __cljn-read-form-from __cljn-read-edn-from __failed-future host-throwable)

(defn identity "Returns its argument." [x] x)

(defn reduce
  "Bootstrap seed: an eager left fold without the `reduced` short-circuit,
  which the bootstrap's own loading (strings, walk) needs before the
  compiled core's tranche replaces it with the full `reduce` (#1199)."
  ([f coll]
   (if (empty? coll)
     (f)
     (reduce f (first coll) (rest coll))))
  ([f acc coll]
   (if (empty? coll)
     acc
     (recur f (f acc (first coll)) (rest coll)))))

(defn filter
  "Returns a lazy seq of the items of `coll` for which `pred` is truthy;
  `(filter pred)` returns a transducer. Realizing a cell calls `pred` on the
  items up to the next match, one at a time, without the JVM's chunks. The
  compiled core's `filter` uses a runtime native, so the interpreter keeps
  this definition (#1198)."
  ([pred]
   (fn [rf]
     (fn
       ([] (rf))
       ([result] (rf result))
       ([result input] (if (pred input) (rf result input) result)))))
  ([pred coll]
   (lazy-seq
     (loop [s (seq coll)]
       (when s
         (let [x (first s)]
           (if (pred x)
             (cons x (filter pred (rest s)))
             (recur (next s)))))))))

(defn iterate
  "Returns the infinite seq of `x`, `(f x)`, `(f (f x))` and so on; each item
  is computed when its cell is first read and kept, and `next` does not
  compute the next item, as on the JVM. The compiled core's
  `iterate` is a runtime object, so the interpreter keeps this definition
  (#1198)."
  [f x]
  (cons x (__cljn-lazy-non-empty (fn [] (iterate f (f x))))))

(defn repeat
  "`(repeat x)` returns the infinite lazy seq of `x`; `(repeat n x)` a list of
  `n` copies after coercion to a long, empty for a nonpositive count. The
  compiled core's `repeat` is a runtime object, so the interpreter keeps
  this definition (#1198, #1396)."
  ([x] (__cljn-lazy-non-empty (fn [] (cons x (repeat x)))))
  ([n x]
   (loop [i (long n) acc (list)]
     (if (pos? i)
       (recur (dec i) (cons x acc))
       acc))))

(defn reverse
  "The items of `coll` in reverse order, as a list."
  [coll]
  (reduce (fn [acc x] (cons x acc)) (list) coll))

(defn set
  "A set of the distinct items of `coll`, in the JVM hash order (#1201).
  An existing set keeps its comparator and loses its metadata (#1392).
  `(set nil)` is `#{}` (#1227)."
  [coll]
  (if (set? coll) (with-meta coll nil) (apply hash-set coll)))

(defn nth-count
  "The number of items, counted by a fold. Bootstrap helper, not in
  clojure.core."
  [coll]
  (reduce (fn [acc _] (+ acc 1)) 0 coll))

(defn last
  "The last item, or nil for an empty `coll`. Linear."
  [coll]
  (if (empty? (rest coll))
    (first coll)
    (recur (rest coll))))

(defn nnext "`(next (next coll))` (#968)." [coll] (next (next coll)))

(defn second "The second item, or nil." [coll] (first (rest coll)))

(defn constantly "A function of any arguments that returns `x`." [x] (fn [& _] x))

(defn inc-by
  "A function adding `n` to its argument. Bootstrap helper."
  [n]
  (fn [x] (+ x n)))

(defn sum "The sum of the items. Bootstrap helper." [coll] (reduce + 0 coll))

(defn max-of
  "The largest item; fails on an empty `coll`. Bootstrap helper."
  [coll]
  (reduce max coll))

(defn min-of
  "The smallest item; fails on an empty `coll`. Bootstrap helper."
  [coll]
  (reduce min coll))

(defn count-if
  "The number of items for which `pred` is truthy. Bootstrap helper."
  [pred coll]
  (reduce (fn [acc x] (if (pred x) (+ acc 1) acc)) 0 coll))

(defn vary-meta
  "Returns `x` with the metadata `(apply f (meta x) args)` (#994). A value that
  cannot carry metadata returns unchanged."
  [x f & args]
  (with-meta x (apply f (meta x) args)))

(defn deref
  "The value of `reference`: a Var's, an atom's or volatile's, or a delay's
  or future's (#1237). A delay runs its function at the first deref and keeps
  the value. The bootstrap's futures are realized when they are created, so
  the timeout arity returns the value without waiting. An unfulfilled promise
  returns the timeout value in that arity and reports an error for untimed
  deref because the bootstrap has no other thread to deliver it."
  ([reference]
   (let [thunk (__delay-thunk reference)]
     (if thunk (__realize! reference (thunk)) (__deref reference))))
  ([reference _timeout-ms timeout-val]
   (if (__pending-promise? reference) timeout-val (deref reference))))

(defn force
  "The value of delay `x`, running it once; any other value is itself."
  [x]
  (if (delay? x) (deref x) x))

(defn future-call
  "A future of `(f)`. The bootstrap calls `f` in the calling thread, as
  ADR-0030 AD8 allows, so the future is realized when it is returned. What `f`
  throws is kept: each `deref` throws a java.util.concurrent.ExecutionException
  over it, as on the JVM (#1363)."
  [f]
  (let [outcome (try [true (f)] (catch Throwable e [false e]))
        value (second outcome)]
    (if (first outcome)
      (__future value)
      (__failed-future
       (fn [] (throw (host-throwable 'java.util.concurrent.ExecutionException
                                     (str value) value nil)))))))

(def ^:dynamic ^:private __agent-sends
  "Collects sends issued by the currently running action until it succeeds."
  nil)

(defn- check-agent-state
  "Returns state when the validator accepts it, or throws."
  [validator state]
  (when (and validator (not (validator state)))
    (throw (IllegalStateException. "Invalid reference state")))
  state)

(defn agent
  "Creates a bootstrap agent whose actions run on the calling thread (AD8).
  Supports a validator, an error handler and :continue or :fail error mode."
  [state & {:keys [validator] handler :error-handler requested-mode :error-mode}]
  (let [mode (or requested-mode (if handler :continue :fail))]
    (when-not (#{:continue :fail} mode)
      (throw (IllegalArgumentException. "Invalid agent error mode")))
    (__cljn-host-object 'clojure.lang.Agent
                        [(check-agent-state validator state) nil
                         validator handler mode])))

(defn agent-error
  "Returns the failure of a bootstrap agent in :fail mode, or nil."
  [a]
  (cond
    (instance? clojure.lang.Agent a) (__cljn-host-object-slot a 1)
    (nil? a) (throw (host-throwable 'java.lang.NullPointerException
                                   "Cannot invoke \"clojure.lang.Agent.getError()\" because \"a\" is null"
                                   nil nil))
    :else (throw (host-throwable 'java.lang.ClassCastException
                                 (str "class " (class a) " cannot be cast to class clojure.lang.Agent")
                                 nil nil))))

(defn- report-agent-error
  "Stores a failed action in :fail mode and calls the optional error handler."
  [a error]
  (when (= :fail (__cljn-host-object-slot a 4))
    (__cljn-host-object-set! a 1 error))
  (when-let [handler (__cljn-host-object-slot a 3)]
    (try (handler a error) (catch Throwable _ nil)))
  nil)

(defn- run-agent-action
  "Commits a validated action result and returns the sends issued by that action."
  [a f args]
  (when-not (agent-error a)
    (let [sends (atom [])]
      (binding [__agent-sends sends]
        (try
          (let [state (apply f (__cljn-host-object-slot a 0) args)
                validator (__cljn-host-object-slot a 2)]
            (__cljn-host-object-set! a 0 (check-agent-state validator state))
            @sends)
          (catch Throwable e (report-agent-error a e)))))))

(defn- drain-agent-actions
  "Runs accepted actions in FIFO order, including sends deferred by them."
  [action]
  (loop [queue (conj clojure.lang.PersistentQueue/EMPTY action)]
    (when-let [[a f args] (peek queue)]
      (recur (into (pop queue) (run-agent-action a f args))))))

(defn send
  "Dispatches an agent action. Runs it before returning at top level, or
  defers it until the enclosing agent action succeeds. Returns the agent."
  [a f & args]
  (when-let [error (agent-error a)]
    (throw (host-throwable 'java.lang.RuntimeException "Agent is failed, needs restart" error nil)))
  (let [action [a f args]]
    (if __agent-sends
      (swap! __agent-sends conj action)
      (drain-agent-actions action)))
  a)

(defn send-off
  "Dispatches a potentially blocking action. The bootstrap uses the same
  calling thread for send and send-off."
  [a f & args]
  (apply send a f args))

(defn await
  "Waits for previously sent actions. Top-level sends already ran on the
  calling thread. Waiting inside an agent action is an error."
  [& _agents]
  (when __agent-sends
    (throw (IllegalStateException. "Can't await in agent action")))
  nil)

(defn __notify-watches
  "Calls each watch of atom `a` with its key, `a`, `old` and `value`, in the
  order they were added, as the JVM does after every change (#1237)."
  [a old value]
  (reduce (fn [_ watch] ((second watch) (first watch) a old value)) nil (__watches a))
  nil)

(defn reset!
  "Sets atom `a` to `v`, notifies its watches and returns `v`."
  [a v]
  (let [old (deref a)]
    (__reset! a v)
    (__notify-watches a old v)
    v))

(defn swap!
  "Sets atom `a` to `(apply f @a args)` and returns the new value (#994). The
  bootstrap is single-threaded, so `f` runs exactly once."
  [a f & args]
  (reset! a (apply f (deref a) args)))

(defn swap-vals!
  "Sets atom `a` to `(apply f @a args)` and returns `[old new]`."
  [a f & args]
  (let [old (deref a)
        value (apply f old args)]
    (reset! a value)
    [old value]))

(defn reset-vals!
  "Sets atom `a` to `v` and returns `[old v]`."
  [a v]
  (let [old (deref a)]
    (reset! a v)
    [old v]))

(defn compare-and-set!
  "Sets atom `a` to `value` when its value is `identical?` to `old`,
  notifying its watches, and returns whether it did."
  [a old value]
  (if (__compare-and-set! a old value)
    (do (__notify-watches a old value) true)
    false))

(defn vswap!
  "Sets volatile `v` to `(apply f @v args)` and returns the new value. The JVM
  defines it as a macro."
  [v f & args]
  (vreset! v (apply f (deref v) args)))

(defn memoize
  "A function that calls `f` once per distinct argument list and returns the
  cached result afterwards."
  [f]
  (let [cache (atom {})]
    (fn [& args]
      (if (contains? (deref cache) args)
        (get (deref cache) args)
        (let [result (apply f args)]
          (swap! cache assoc args result)
          result)))))

;; Collection and function helpers of build-time macros (#1070, #1072). They
;; are eager: a JVM lazy sequence is a list here.

(defn boolean "`x` coerced to a boolean: false only for nil and false (#1071)." [x]
  (if x true false))

(defn ffirst "`(first (first coll))` (#1072)." [coll] (first (first coll)))

(defn key "The key of map entry `e`, a `[key value]` vector here (#1070)." [e] (nth e 0))

(defn val "The value of map entry `e`, a `[key value]` vector here (#1070)." [e] (nth e 1))

(defn into
  "Bootstrap seed: `to` with every item of `from` added by `conj`, which the
  compiled core's tranche replaces (#1199)."
  ([] [])
  ([to] to)
  ([to from] (reduce conj to from)))

(declare list*)

(defn apply
  "Applies f to leading arguments and the items of the final collection.
  Bootstrap calls in head position reuse the evaluator's eager spread."
  ([f args] (clojure.core/apply f args))
  ([f a args] (clojure.core/apply f a args))
  ([f a b args] (clojure.core/apply f a b args))
  ([f a b c & more] (clojure.core/apply f a b c (clojure.core/apply list* more))))

(defn list*
  "A seq of the leading items followed by the items of the last argument; nil
  when the only argument is empty (#1070)."
  ([args] (seq args))
  ([x args] (cons x args))
  ([x y & more] (cons x (apply list* y more))))

(defn merge
  "The maps conjoined left to right, a later key replacing an earlier one; nil
  when every argument is nil or there are none (#1070)."
  [& maps]
  (when (some identity maps)
    (reduce (fn [acc m] (conj (or acc {}) m)) maps)))

(defn flatten
  "The non-sequential leaves of nested sequential collections, depth first, as
  a list; empty for a value that is not sequential (#1070)."
  [x]
  (if (sequential? x)
    (mapcat (fn [item] (if (sequential? item) (flatten item) (list item))) x)
    (list)))

(defn partial
  "A function that calls `f` with `args` followed by its own arguments (#1072)."
  [f & args]
  (fn [& more] (apply f (concat args more))))

(defn comp
  "The composition of the functions, applied right to left; `identity` with
  none (#1072)."
  ([] identity)
  ([f] f)
  ([f & fs]
   (let [g (apply comp fs)]
     (fn [& args] (f (apply g args))))))

(defn juxt
  "A function that returns the vector of the results of applying each of `fs`
  to its arguments, in order; eager, at least one function (#1123)."
  [f & fs]
  (let [all (cons f fs)]
    (fn [& args]
      (reduce (fn [acc g] (conj acc (apply g args))) [] all))))

(defn not-empty
  "`coll` when it has an element, else nil; works on any seqable (#1123)."
  [coll]
  (when (seq coll) coll))

(defn update
  "`m` with the value at `k` replaced by `(apply f (get m k) args)`; works on
  maps, nil and vectors by index, as `assoc` does (#1113)."
  [m k f & args]
  (assoc m k (apply f (get m k) args)))

(defn complement
  "A function returning the logical negation of `f` (#1072)."
  [f]
  (fn [& args] (not (apply f args))))

(defn filterv
  "A vector of the items for which `pred` is truthy (#1072)."
  [pred coll]
  (reduce (fn [acc x] (if (pred x) (conj acc x) acc)) [] coll))

;; Realizing and chunking helpers (#922). Bootstrap sequences are already
;; eager, so doall and dorun only return.

;; Transients (#1224, #1360): a host object of the JVM's transient class
;; whose slot 0 holds the persistent collection and slot 1 whether it is still
;; editable. The bang operations replace slot 0 and return the transient; a
;; receiver that is no transient throws the JVM's ClassCastException, or for
;; nil its NullPointerException, as the runtime's `70_transients.c` does, and
;; a transient used after `persistent!` throws IllegalAccessError, as on the
;; JVM, where the runtime aborts.

(def __transient-classes
  "The classes of the transients `transient` builds."
  '#{clojure.lang.PersistentVector$TransientVector
     clojure.lang.PersistentArrayMap$TransientArrayMap
     clojure.lang.PersistentHashMap$TransientHashMap
     clojure.lang.PersistentHashSet$TransientHashSet})

(defn __transient-class
  "The JVM class of the transient of collection `coll`."
  [coll]
  (cond
    (vector? coll) 'clojure.lang.PersistentVector$TransientVector
    (set? coll) 'clojure.lang.PersistentHashSet$TransientHashSet
    (> (count coll) 8) 'clojure.lang.PersistentHashMap$TransientHashMap
    :else 'clojure.lang.PersistentArrayMap$TransientArrayMap))

(defn transient
  "A new transient of vector, map or set `coll`, without its metadata."
  [coll]
  (__cljn-host-object (__transient-class coll) [(with-meta coll nil) true]))

(defn __transient-value
  "The collection transient `t` holds. A receiver that is no transient throws
  the cast error to `target`, nil the NullPointerException `null-message`; a
  transient after `persistent!` throws IllegalAccessError. Bootstrap helper."
  [t target null-message]
  (cond
    (not (contains? __transient-classes (__cljn-host-object-class t)))
    (throw-cast-error (if (nil? t) null-message target) t)
    (__cljn-host-object-slot t 1) (__cljn-host-object-slot t 0)
    :else (throw (IllegalAccessError. "Transient used after persistent! call"))))

(defn __transient-update!
  "Replaces the collection of transient `t` with `(f coll)` and returns `t`,
  validating `t` as [[__transient-value]] does. Bootstrap helper."
  [t target null-message f]
  (__cljn-host-object-set! t 0 (f (__transient-value t target null-message)))
  t)

(def __conj-npe
  "Cannot invoke \"clojure.lang.ITransientCollection.conj(Object)\" because \"coll\" is null")

(defn persistent!
  "The persistent collection of transient `coll`, which can no longer change."
  [coll]
  (let [value (__transient-value
               coll "clojure.lang.ITransientCollection"
               "Cannot invoke \"clojure.lang.ITransientCollection.persistent()\" because \"coll\" is null")]
    (__cljn-host-object-set! coll 1 false)
    value))

(defn conj!
  "Adds `x` to transient `coll`; with no arguments a new transient vector, as
  on the JVM."
  ([] (transient []))
  ([coll] coll)
  ([coll x]
   (__transient-update! coll "clojure.lang.ITransientCollection" __conj-npe
                        (fn [value] (conj value x)))))

(defn assoc!
  "Associates each key with its value in transient `coll`."
  [coll k v & kvs]
  (__transient-update!
   coll "clojure.lang.ITransientAssociative"
   "Cannot invoke \"clojure.lang.ITransientAssociative.assoc(Object, Object)\" because \"coll\" is null"
   (fn [value] (apply assoc value k v kvs))))

(defn dissoc!
  "Removes each key from transient map `m`."
  [m k & ks]
  (__transient-update!
   m "clojure.lang.ITransientMap"
   "Cannot invoke \"clojure.lang.ITransientMap.without(Object)\" because \"map\" is null"
   (fn [value] (apply dissoc value k ks))))

(defn pop
  "Vector `coll` without its last element, list `coll` without its first and
  PersistentQueue `coll` without its front; nil for nil. An empty vector or
  list throws and an empty queue is returned unchanged, as on the JVM."
  [coll]
  (cond
    (nil? coll) nil
    (= 'clojure.lang.PersistentQueue (__cljn-host-object-class coll)) (__cljn-queue-pop coll)
    (vector? coll) (if (empty? coll)
                     (throw (IllegalStateException. "Can't pop empty vector"))
                     (with-meta (vec (butlast coll)) (meta coll)))
    (empty? coll) (throw (IllegalStateException. "Can't pop empty list"))
    :else (rest coll)))

(defn pop!
  "Removes the last element of transient vector `coll`."
  [coll]
  (__transient-update!
   coll "clojure.lang.ITransientVector"
   "Cannot invoke \"clojure.lang.ITransientVector.pop()\" because \"coll\" is null"
   pop))

(defn disj!
  "Removes each key from transient set `s`."
  [s k & ks]
  (__transient-update!
   s "clojure.lang.ITransientSet"
   "Cannot invoke \"clojure.lang.ITransientSet.disjoin(Object)\" because \"set\" is null"
   (fn [value] (apply disj value k ks))))

(defn subvec
  "The elements of vector `v` from `start` up to `end`, the end of `v` by
  default, as a vector. Unlike the JVM, the result copies the elements."
  ([v start] (subvec v start (count v)))
  ([v start end]
   (if (and (<= 0 start) (<= start end) (<= end (count v)))
     (vec (take (- end start) (drop start v)))
     (throw (IndexOutOfBoundsException.)))))

;; Protocols (#1224). The protocol macros expand to these helpers (see
;; protocols.rs).
;; INVARIANT: a protocol is the map `{:name :var :impls :__impls}` that its
;; Var `:var` holds, replaced by `alter-var-root` on each extension, as on the
;; JVM (#1357). `:__impls` is a vector of `[type-name methods]` in extension
;; order, without two entries for one type, `methods` a map from method name
;; string to fn; `:impls` maps each class that `extend`, `extend-type` or
;; `extend-protocol` extended (nil for nil) to its methods by keyword, as the
;; JVM's, leaving out the types that implement the protocol inline. A
;; reified value is a map from `:clojure.core/reify` to
;; `{protocol-name methods}`, without metadata, which natives such as `get`
;; would drop.

(defn __method-names
  "`method-map` with each key, a keyword or string, as its name string.
  Bootstrap helper of the protocol macros."
  [method-map]
  (into {} (map (fn [entry] [(name (first entry)) (second entry)]) method-map)))

(defn __protocol
  "A new protocol named `pname` in the current namespace, held by Var
  `pvar`. Bootstrap helper of `defprotocol` and `definterface`."
  [pname pvar]
  {:name (str *ns* "/" pname) :var pvar :impls {} :__impls []})

(defn __extend-inline!
  "Makes `method-map` the implementation of `protocol` for the type
  `extended`, a class symbol or nil, replacing an earlier one, without an
  `:impls` entry, as a type that implements `protocol` inline. Bootstrap
  helper of `deftype` and `defrecord`."
  [protocol extended method-map]
  (let [tname (if (nil? extended) "nil" (str extended))
        entry [tname (__method-names method-map)]
        others (fn [impls] (vec (remove (fn [impl] (= (first impl) tname)) impls)))]
    (alter-var-root (:var protocol)
                    (fn [state] (assoc state :__impls (conj (others (:__impls state)) entry))))
    nil))

(defn __extend!
  "Makes `method-map` the implementation of `protocol` for the type
  `extended`, a class symbol or nil, replacing an earlier one, and records
  it in `:impls` under the class `extended` names, by method keyword.
  Bootstrap helper of `extend-type`, `extend-protocol` and `extend`."
  [protocol extended method-map]
  (__extend-inline! protocol extended method-map)
  (let [found (when (some? extended) (resolve extended))
        klass (if (symbol? found) found extended)
        by-keyword (into {} (map (fn [entry] [(keyword (name (first entry))) (second entry)])
                                 method-map))]
    (alter-var-root (:var protocol)
                    (fn [state] (assoc state :impls (assoc (:impls state) klass by-keyword))))
    nil))

(defn __extend-computed!
  "Extends `protocol` with `method-map` for class value `extended`, computed
  at run time, such as `(class x)` (#1355). A class of functions extends
  nothing: each JVM function has its own class, which reaches no other
  function, while every function here shares one, as in compiled code.
  Bootstrap helper of `extend-type`, `extend-protocol` and `extend`."
  [protocol extended method-map]
  (when-not (contains? #{'clojure.lang.AFunction 'clojure.lang.AFn
                         'clojure.lang.IFn 'clojure.lang.Fn}
                       extended)
    (__extend! protocol extended method-map)))

(defn __reify
  "A value implementing each `[protocol methods]` section, keyed by the
  protocol's name or, for a core interface or `Object` (#1366), by the class
  name string the section holds. Bootstrap helper of `reify`."
  [& sections]
  {:clojure.core/reify
   (into {} (map (fn [section]
                   (let [head (first section)]
                     [(if (string? head) head (:name head)) (__method-names (second section))]))
                 sections))})

(defn __protocol-impls
  "The method maps of protocol state `state` that apply to `x`, most specific
  first: its reified methods, then the types other than `Object`, a protocol
  interface the type of `x` implements inline among them, `Class` first for
  a class value (#1349), then its own class, such as a record's (#1267),
  then a subclass before its
  superclass and else the type extended last first, then `Object`.
  Bootstrap helper."
  [state x]
  (let [reified (when (map? x) (get (get x :clojure.core/reify) (:name state)))
        applicable (filter (fn [impl] (or (__instance-of? (first impl) x)
                                          (__implements? (first impl) x)))
                           (:__impls state))
        object? (fn [impl] (contains? #{"Object" "java.lang.Object"} (first impl)))
        own (__class-name x)
        ;; A class value is a Class before it is a Symbol (#1349).
        class-impl? (fn [tname] (and (symbol? x) (contains? #{"Class" "java.lang.Class"} tname)))
        depth (fn [tname] (cond (class-impl? tname) Long/MAX_VALUE
                                (= tname own) (dec Long/MAX_VALUE)
                                :else (__class-depth tname)))
        specific (sort-by (fn [impl] (- (depth (first impl))))
                          (reverse (remove object? applicable)))]
    (concat (if reified (list reified) ())
            (map second specific)
            (map second (filter object? applicable)))))

(defn __protocol-method
  "The fn of method `mname` of `protocol`, dispatching on its first argument.
  Bootstrap helper of `defprotocol`."
  [protocol mname]
  (fn [x & args]
    (let [state (deref (:var protocol))
          found (first (filter (fn [method-map] (contains? method-map mname))
                               (__protocol-impls state x)))]
      (if found
        (apply (get found mname) x args)
        (throw (IllegalArgumentException.
                (str "No implementation of method: :" mname " of protocol: #'"
                     (:name state) " found for class: " (__class-name x))))))))

(defn satisfies?
  "Whether `x` has an implementation of `protocol`, reified or by type."
  [protocol x]
  (some? (seq (__protocol-impls (deref (:var protocol)) x))))

;; Multimethods (#1090). `defmulti` and `defmethod` expand to `__multi-fn` and
;; `__add-method` (see multimethods.rs).
;; INVARIANT: a multimethod is a fn closing over an atom of
;; `{:name :default :hierarchy :prefers :methods}`; called with the single argument
;; `__multi-table` it returns that atom instead of dispatching.
;; Hierarchy dispatch (#1272) uses the compiled core's `isa?` through
;; `__cljn-multi-isa-key`, once the compiled core's `derive` or a
;; `:hierarchy` option has activated it, as the native runtime's isa hook.

(def __multi-table :clojure.core/__multi-table)

;; INVARIANT: true once a hierarchy exists that dispatch must consult.
(def __multi-isa-active (atom false))

(defn __cljn-multi-isa-hook!
  "Activates hierarchy dispatch; `_hook` is the native runtime's chooser,
  which the interpreter does not need. Called by the compiled core's
  `derive` and `__cljn-multi-hierarchy!` (#1272). Bootstrap helper."
  [_hook]
  (reset! __multi-isa-active true)
  nil)

(defn __multi-method
  "The method of multimethod state `state` for `dispatch-value`: the exact
  one, else the one of the dispatch value it reaches by `isa?` in its
  hierarchy once hierarchy dispatch is active (#1272) or for a class name
  symbol, which reaches its superclasses and interfaces as in the native
  runtime (#1305), else its default method, else nil. Bootstrap helper."
  [state dispatch-value]
  (let [table (:methods state)]
    (if (contains? table dispatch-value)
      (get table dispatch-value)
      (let [k (when (or (deref __multi-isa-active) (symbol? dispatch-value))
                (__cljn-multi-isa-key (:hierarchy state) (:prefers state)
                                      dispatch-value (keys table)))]
        (get table (if (nil? k) (:default state) k))))))

(defn __multi-call
  "Calls the method of multimethod state `state` for `args`; without one,
  throws the JVM's IllegalArgumentException. Bootstrap helper."
  [state dispatch args]
  (let [dispatch-value (apply dispatch args)
        method (__multi-method state dispatch-value)]
    (if method
      (apply method args)
      (throw (IllegalArgumentException.
              (str "No method in multimethod '" (:name state)
                   "' for dispatch value: " dispatch-value))))))

(defn __multi-fn
  "A multimethod named `mname` that dispatches on `(apply dispatch args)`;
  `default` is the dispatch value of its fallback method and `hierarchy` the
  reference of its `:hierarchy` option, or nil for the global hierarchy.
  Bootstrap helper of `defmulti`."
  [mname dispatch default hierarchy]
  (when (some? hierarchy) (__cljn-multi-isa-hook! nil))
  (let [state (atom {:name mname :default default :hierarchy hierarchy :methods {}
                     :dispatch dispatch})]
    (fn [& args]
      (if (= args (list __multi-table))
        state
        (__multi-call (deref state) dispatch args)))))

;; INVARIANT: true once a method other than `:default` was added to
;; `print-method`, so the printing natives consult it (#1357).
(def __print-methods-active (atom false))

(defn __add-method
  "Makes `method` the method of `multifn` for `dispatch-value` and returns
  `multifn`; a `print-method` method other than `:default` activates the
  printing hook. Bootstrap helper of `defmethod`."
  [multifn dispatch-value method]
  (swap! (multifn __multi-table)
         (fn [state] (assoc state :methods (assoc (:methods state) dispatch-value method))))
  (when (and (not= dispatch-value :default)
             (= "print-method" (str (:name (deref (multifn __multi-table))))))
    (reset! __print-methods-active true))
  multifn)

(defn methods
  "The map of dispatch values to methods of multimethod `multifn`."
  [multifn]
  (:methods (deref (multifn __multi-table))))

(defn get-method
  "The method of `multifn` for `dispatch-value` as a call would choose it: the
  exact one, then by hierarchy (#1272), else its default method, else nil."
  [multifn dispatch-value]
  (__multi-method (deref (multifn __multi-table)) dispatch-value))

(defn __cljn-host-getMethod-1
  "`(.getMethod multifn dv)`: the method `get-method` chooses (#1347).
  Bootstrap counterpart of the compiled core's member function."
  [multifn dv]
  (get-method multifn dv))

(defn __cljn-host-dispatchFn-0
  "`(.dispatchFn multifn)`: the dispatch function of `multifn` (#1347).
  Bootstrap counterpart of the compiled core's member function."
  [multifn]
  (:dispatch (deref (multifn __multi-table))))

(defn prefer-method
  "Makes `multifn` prefer dispatch value `x` to `y` when both match a call
  by hierarchy (#1272) and returns `multifn`. Unlike the JVM, a contradicting
  earlier preference is not rejected."
  [multifn x y]
  (swap! (multifn __multi-table)
         (fn [state]
           (let [table (:prefers state)]
             (assoc state :prefers (assoc table x (conj (get table x #{}) y))))))
  multifn)

(defn remove-method
  "Removes the method of `multifn` for `dispatch-value` and returns `multifn`."
  [multifn dispatch-value]
  (swap! (multifn __multi-table)
         (fn [state] (assoc state :methods (dissoc (:methods state) dispatch-value))))
  multifn)

;; Set, partition and tree helpers that macros call while they expand (#1221).

(defn partition-by
  "A list of lists, one per run of consecutive items of `coll` for which `f`
  returns the same value. Eager, unlike the JVM's lazy sequence (#1221); a
  build session replaces it with the compiled core's lazy `partition-by`
  (#1285)."
  [f coll]
  (loop [xs (seq coll) runs [] run [] run-key nil]
    (if xs
      (let [x (first xs) k (f x)]
        (if (or (empty? run) (= k run-key))
          (recur (next xs) runs (conj run x) k)
          (recur (next xs) (conj runs (apply list run)) [x] k)))
      (apply list (if (empty? run) runs (conj runs (apply list run)))))))

(defn tree-seq
  "The nodes of the tree at `root` in depth-first pre-order: `children` gives
  the children of each node for which `branch?` is true. Eager, unlike the
  JVM's lazy sequence (#1221); a build session replaces it with the compiled
  core's lazy `tree-seq` (#1285)."
  [branch? children root]
  (loop [stack (list root) nodes []]
    (if (seq stack)
      (let [node (first stack)
            more (rest stack)]
        (recur (if (branch? node) (concat (children node) more) more)
               (conj nodes node)))
      (apply list nodes))))

;; -- Sorting (#1233) --------------------------------------------------------

(defn __comparator-order
  "The order of `a` and `b` under comparator `cmp`, as the JVM calls a Clojure
  function used as a `java.util.Comparator`: a true result orders `a` first, a
  false one asks `(cmp b a)` for 1 or 0, and a number is truncated to an int."
  [cmp a b]
  (let [r (cmp a b)]
    (cond (true? r) -1
          (false? r) (if (cmp b a) 1 0)
          :else (int r))))

(defn __merge-sorted
  "The items of the sorted collections `xs` and `ys`, merged by `order`. On a
  tie the item of `xs` comes first, which keeps the sort stable."
  [order xs ys]
  (loop [xs (seq xs) ys (seq ys) out []]
    (cond (nil? xs) (into out ys)
          (nil? ys) (into out xs)
          (pos? (order (first xs) (first ys))) (recur xs (next ys) (conj out (first ys)))
          :else (recur (next xs) ys (conj out (first xs))))))

(defn __merge-sort
  "The vector `v` sorted by `order`, a stable merge sort: O(n log n)
  comparisons and a recursion depth of log2 n."
  [order v]
  (if (< (count v) 2)
    v
    (let [half (quot (count v) 2)]
      (__merge-sorted order
                      (__merge-sort order (vec (take half v)))
                      (__merge-sort order (vec (drop half v)))))))

(defn sort
  "The items of `coll` ordered by `compare`, or by comparator `cmp`: a function
  that returns a number, as `compare` does, or a boolean, as `<` does. Returns
  a seq, `()` for an empty `coll`. Eager and stable, as the JVM's
  `java.util.Arrays/sort`. Unlike the JVM, the result does not carry the
  metadata of `coll`."
  ([coll] (sort compare coll))
  ([cmp coll]
   (let [sorted (__merge-sort (fn [a b] (__comparator-order cmp a b)) (vec coll))]
     (if (empty? sorted) (list) (seq sorted)))))

(defn sort-by
  "The items of `coll` ordered by `(keyfn item)`, compared with `compare` or
  with comparator `cmp`, as `sort` orders them. `keyfn` runs on both items of
  every comparison. Eager and stable."
  ([keyfn coll] (sort-by keyfn compare coll))
  ([keyfn cmp coll] (sort (fn [a b] (cmp (keyfn a) (keyfn b))) coll)))

(defn instance?
  "Whether `x` is an instance of class `c`. The reflective form of the same
  name does the work; this definition makes it a value, for `partial` or
  `map` (#1280)."
  [c x]
  (instance? c x))

(defn macroexpand-1
  "The form one expansion of the macro call `form` yields, or `form` itself.
  The reflective form of the same name does the work; this definition makes
  it a value, for `map` or `comp` (#1153)."
  [form]
  (macroexpand-1 form))

(defn macroexpand
  "`form` expanded with `macroexpand-1` until its head is not a macro. A
  value for the reflective form of the same name (#1153)."
  [form]
  (macroexpand form))

(defn install-timestamp-print!
  "Does nothing: the bootstrap printer already prints a java.sql.Timestamp
  as the `#inst` literal the compiled core's installer sets up (#1280,
  #1351). Bootstrap counterpart of that installer, which
  `(Timestamp. millis)` calls."
  []
  nil)

(defmulti print-method
  "Writes the printed form of `x` to the writer `writer`; returns nil.
  Dispatches on `(class x)`, as the compiled core's multimethod, so a
  program's `defmethod`, `prefer-method` and explicit calls work (#1349).
  The `:default` method prints `x` with `pr`. Once the program adds another
  method, `pr`, `prn`, `print`, `println`, `pr-str`, `print-str` and the
  elements of a collection given to `str` print through it, as on the JVM
  (#1357)."
  (fn [x _writer] (class x)))

(defmethod print-method :default [x writer]
  (binding [*out* writer] (pr x))
  nil)

(defmulti print-dup
  "Writes the duplication form of x to writer. Class-specific methods
  override the compiled core's shared default formatter."
  (fn [x _writer] (class x)))

(defmethod print-dup :default [x writer]
  (__cljn-print-dup-default x writer))

;; EDN with tags (#1358): `__cljn-read-edn-tagged` (reading.rs) marks each
;; `#tag value` as `(clojure.core/__cljn-edn-tag tag value)`.

(defn __edn-untag
  "`x` with each tag marker replaced by `(tagfn tag value)`, its value untagged
  first, so tag functions run innermost first and in reading order, as
  clojure.lang.EdnReader calls them. Bootstrap helper."
  [x tagfn]
  (let [untag (fn [y] (__edn-untag y tagfn))]
    (cond
      (and (seq? x) (= 'clojure.core/__cljn-edn-tag (first x)))
      (tagfn (second x) (untag (nth x 2)))
      (map? x) (into {} (map (fn [entry] [(untag (key entry)) (untag (val entry))]) x))
      (vector? x) (mapv untag x)
      (set? x) (into #{} (map untag x))
      (seq? x) (apply list (map untag x))
      :else x)))

(defn __cljn-read-string-tagged
  "The first EDN value of string `s`, each `#tag value` replaced by
  `(tagfn tag value)`, as the runtime's `cljn_read_string_tagged` reads it for
  `clojure.edn/read-string`; malformed input throws an ex-info of `{:kind :invalid-input}`
  and a throw out of `tagfn` propagates (#1358)."
  [s tagfn]
  (let [parsed (__cljn-read-edn-tagged s)]
    (if (nil? parsed)
      (throw (ex-info "read-string: EDN inválido" {:kind :invalid-input}))
      (__edn-untag (first parsed) tagfn))))

(defn read-line
  "Reads one line from the current input reader and returns nil at EOF."
  []
  (read-line-from *in*))

(defn read-from
  "The next form of native reader `r` in the Clojure syntax, as the runtime's
  `cljn_read_from` reads it for `read`; text the reader rejects throws an
  ex-info of `{:kind :invalid-input}` (#1363). Bootstrap helper."
  [r]
  (let [parsed (__cljn-read-form-from r)]
    (if (nil? parsed)
      (throw (ex-info "read: entrada inválida" {:kind :invalid-input}))
      (first parsed))))

(defn __cljn-read-from-tagged
  "The next EDN value of native reader `r`, each `#tag value` replaced by
  `(tagfn tag value)`, as the runtime's `cljn_read_from_tagged` reads it for
  `clojure.edn/read`; text the reader rejects throws an ex-info of
  `{:kind :invalid-input}` (#1363)."
  [r tagfn]
  (let [parsed (__cljn-read-edn-from r)]
    (if (nil? parsed)
      (throw (ex-info "read: EDN inválido" {:kind :invalid-input}))
      (__edn-untag (first parsed) tagfn))))

(defn __print-method-text
  "The text the program's `print-method` method for the class of `x` writes,
  or nil when only the `:default` method applies, which prints natively.
  Bootstrap helper of the printing natives (#1357)."
  [x]
  (let [method (get-method print-method (class x))]
    (when-not (identical? method (get-method print-method :default))
      (let [writer (string-writer)]
        (method x writer)
        (writer->string writer)))))

(def __array-classes
  "The JVM binary names of the array classes `Class/forName` finds, as the
  compiled build's class table holds them (#1355)."
  #{"[B" "[C" "[D" "[F" "[I" "[J" "[S" "[Z" "[Ljava.lang.Object;"})

(defn __cljn-class-names
  "The class table that `Class/forName` calls receive in compiled code; empty
  here, since the bootstrap interpreter finds classes by name (#1355)."
  []
  {})

(defn __class-for-name
  "The class value of class name string `class-name`: an array class of
  `__array-classes` as its binary name symbol, else the class `resolve`
  finds for the name when that is its full name, so \"String\" is no class.
  Throws ClassNotFoundException with the name otherwise, as on the JVM
  (#1355). Bootstrap helper of `Class/forName`."
  [class-name]
  (if (contains? __array-classes class-name)
    (symbol class-name)
    (let [found (resolve (symbol class-name))]
      (if (and (symbol? found) (= (name found) class-name))
        found
        (throw (ClassNotFoundException. class-name))))))

(defn __cljn-host-Class-forName-1
  "`(Class/forName name)` with the compiled build's table `_classes`, which
  the bootstrap interpreter does not need (#1355)."
  [class-name _classes]
  (__class-for-name class-name))

(defn __cljn-host-Pattern-compile-1
  "`(Pattern/compile s)`: the interpreter's regex of string `s`, as
  `re-pattern` makes it, so `instance?`, `re-find` and the Pattern members
  see a Pattern; the compiled core builds a host object instead (#1281)."
  [s]
  (re-pattern s))

(defn __cljn-host-Class-forName-3
  "`(Class/forName name initialize loader)`: `(Class/forName name)` (#1355)."
  [class-name _initialize _loader _classes]
  (__class-for-name class-name))
