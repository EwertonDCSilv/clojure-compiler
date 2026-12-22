;; clojure.test stand-in for scripts/compat_analysis.
;;
;; Loaded only when an analysis configuration sets "use_shim": the analysis puts
;; this directory first on the native source path, so `clojure.test` resolves
;; here instead of failing as an unknown namespace. It is test infrastructure,
;; not part of the compiled standard library. Failures are counted and printed;
;; nothing is thrown out of `is`. The JVM side of an analysis uses the real
;; clojure.test.
(ns clojure.test
  "Minimal clojure.test stand-in used by scripts/compat_analysis to run a
  third-party suite natively until the compiler ships clojure.test (#541-#544).

  Covers is (with thrown? and thrown-with-msg?), are, testing, deftest,
  use-fixtures and run-tests. run-tests-isolated prints one
  CLJCOMPAT-START/CLJCOMPAT-END pair per test and skips the tests named in the
  CLJCOMPAT_SKIP environment variable (comma-separated ns/name), so a crash in
  one test does not hide the others. Differences from clojure.test: no
  report multimethod, no assert-expr extension point, no *testing-vars*,
  and failure output is a plain text summary."
  (:require [clojure.string]))

(def ^:dynamic *testing-contexts*
  "Descriptions of the enclosing testing forms, outermost first."
  [])

(def registry
  "Registered tests as [ns-symbol test-symbol test-fn], in definition order."
  (atom []))

(def counters
  "Running :test, :pass, :fail and :error counts."
  (atom {:test 0 :pass 0 :fail 0 :error 0}))

(def fixtures
  "Fixtures per namespace symbol: {ns {:once [f ...] :each [f ...]}}."
  (atom {}))

(defn report-fail
  "Counts a :fail or :error and prints the form, context, expected and actual values."
  [kind form expected actual msg]
  (swap! counters update kind inc)
  (println (str (if (= kind :fail) "FAIL" "ERROR") " in " (pr-str form)
                (when (seq *testing-contexts*)
                  (str " :: " (apply str (interpose " " *testing-contexts*))))
                (when msg (str " :: " msg))))
  (println "  expected:" (pr-str expected))
  (println "    actual:" (pr-str actual)))

(defn do-report-pass
  "Counts one passing assertion and returns true."
  []
  (swap! counters update :pass inc)
  true)

(defn assert-pred
  "Applies predicate `f` to evaluated `args`; reports the failing call form."
  [form msg pred-name f args]
  (let [result (apply f args)]
    (if result
      (do-report-pass)
      (report-fail :fail form form (list 'not (cons pred-name args)) msg))
    result))

(defn assert-value
  "Passes when `value` is truthy; returns the value."
  [form msg value]
  (if value (do-report-pass) (report-fail :fail form form value msg))
  value)

(defn- check-thrown
  "Classifies exception `e` against the expected class predicate and message regex."
  [form msg klass-ok? re e]
  (cond
    (not (klass-ok? e)) (throw e)
    (and re (not (re-find re (str (ex-message e)))))
    (report-fail :fail form form (ex-message e) msg)
    :else (do-report-pass)))

(defn assert-thrown
  "Passes when `thunk` throws an accepted exception whose message matches `re`."
  [form msg klass-ok? thunk re]
  (try (thunk)
       (report-fail :fail form form :no-exception msg)
       nil
       (catch Throwable e
         (check-thrown form msg klass-ok? re e)
         e)))

(def ^:private pred-heads
  '#{= not= < > <= >= instance? contains? nil? some? true? false? string? empty?
     identical? zero? pos? neg? map? vector? set? keyword? symbol?})

(defn- assertion-form
  "Expansion of one `is` assertion, without the surrounding error handler."
  [form msg]
  (cond
    (and (list? form) (= 'thrown? (first form)))
    `(assert-thrown '~form ~msg (fn [e#] (instance? ~(second form) e#)) (fn [] ~@(drop 2 form)) nil)
    (and (list? form) (= 'thrown-with-msg? (first form)))
    `(assert-thrown '~form ~msg (fn [e#] (instance? ~(second form) e#)) (fn [] ~@(drop 3 form)) ~(nth form 2))
    (and (list? form) (contains? pred-heads (first form)))
    `(assert-pred '~form ~msg '~(first form) ~(first form) (list ~@(rest form)))
    :else `(assert-value '~form ~msg ~form)))

(defmacro is
  "Asserts `form`; an exception during evaluation is reported as an error."
  ([form] `(is ~form nil))
  ([form msg]
   `(try
      ~(assertion-form form msg)
      (catch Throwable t#
        (report-fail :error '~form '~form t# ~msg)
        nil))))

(defn- replace-syms
  "Replaces symbols of `form` found in `smap`, through lists, vectors and maps."
  [smap form]
  (cond
    (symbol? form) (if (contains? smap form) (get smap form) form)
    (list? form) (apply list (map (fn [x] (replace-syms smap x)) form))
    (vector? form) (vec (map (fn [x] (replace-syms smap x)) form))
    (map? form) (reduce (fn [m k] (assoc m (replace-syms smap k) (replace-syms smap (get form k)))) {} (keys form))
    :else form))

(defn- groups
  "Splits `xs` into consecutive groups of `n` items."
  [n xs]
  (if (empty? xs) (list) (cons (take n xs) (groups n (drop n xs)))))

(defn- pair-map
  "Map from each of `ks` to the value at the same position in `vs`."
  [ks vs]
  (if (empty? ks) {} (assoc (pair-map (rest ks) (rest vs)) (first ks) (first vs))))

(defmacro are
  "Expands to one `is` per group of arguments, substituted into `expr`."
  [argv expr & args]
  `(do ~@(map (fn [row] `(is ~(replace-syms (pair-map argv row) expr)))
              (groups (count argv) args))))

(defmacro testing
  "Runs `body` with description `s` added to the failure context."
  [s & body]
  `(binding [*testing-contexts* (conj *testing-contexts* ~s)] ~@body))

(defn register-test
  "Adds a test function to the registry and returns it."
  [test-ns test-name f]
  (swap! registry conj [test-ns test-name f])
  f)

(defmacro deftest
  "Defines `name` as a registered test function."
  [test-name & body]
  `(def ~test-name (register-test '~(ns-name *ns*) '~test-name (fn [] ~@body))))

(defmacro use-fixtures
  "Registers :once or :each fixture functions for the current namespace."
  [kind & fs]
  `(swap! fixtures assoc-in ['~(ns-name *ns*) ~kind] [~@fs]))

(defn- compose
  "Composes fixture functions into one fixture."
  [fs]
  (reduce (fn [f1 f2] (fn [g] (f1 (fn [] (f2 g))))) (fn [g] (g)) fs))

(defn- run-test
  "Runs one test under the :each fixture; an escaping exception counts as an error."
  [each tname f]
  (swap! counters update :test inc)
  (try (each f)
       (catch Throwable t
         (report-fail :error tname tname t "uncaught"))))

(defn run-tests
  "Runs the registered tests of `nss` and prints clojure.test-style totals."
  [& nss]
  (doseq [n nss]
    (println (str "\nTesting " n))
    (let [each (compose (get-in @fixtures [n :each]))]
      ((compose (get-in @fixtures [n :once]))
       (fn [] (doseq [[tn tname f] @registry :when (= tn n)] (run-test each tname f))))))
  (let [r @counters]
    (println (str "\nRan " (:test r) " tests containing " (+ (:pass r) (:fail r) (:error r)) " assertions."))
    (println (str (:fail r) " failures, " (:error r) " errors."))
    r))

(defn- skipped-tests
  "Test names (ns/name) listed in CLJCOMPAT_SKIP."
  []
  (set (remove empty? (clojure.string/split (or (System/getenv "CLJCOMPAT_SKIP") "") #","))))

(defn- run-test-isolated
  "Runs one test between CLJCOMPAT-START and CLJCOMPAT-END lines with its own counts."
  [each full tname f]
  (println "CLJCOMPAT-START" full)
  (flush)
  (let [before @counters
        _ (run-test each tname f)
        after @counters
        delta (fn [k] (- (k after) (k before)))]
    (println "CLJCOMPAT-END" full (delta :pass) (delta :fail) (delta :error))
    (flush)))

(defn- run-namespace-isolated
  "Runs the tests of namespace `n` that are not in `skip`, each isolated."
  [n skip]
  (let [each (compose (get-in @fixtures [n :each]))
        tests (for [[tn tname f] @registry
                    :let [full (str tn "/" tname)]
                    :when (and (= tn n) (not (contains? skip full)))]
                [full tname f])]
    ((compose (get-in @fixtures [n :once]))
     (fn [] (doseq [[full tname f] tests] (run-test-isolated each full tname f))))))

(defn run-tests-isolated
  "Runs each test of the namespace symbols `nss` once and prints its counts."
  [nss]
  (let [skip (skipped-tests)]
    (doseq [n nss] (run-namespace-isolated n skip))))
