;; Compiler-owned native `clojure.test` namespace (issue #1065).
;;
;; Embedded like `clojure.walk`: `(:require [clojure.test ...])` resolves offline to
;; this file, ahead of any `--source-path` root. It defines, runs and reports unit
;; tests with the JVM's console format: `Testing ns`, `FAIL in (t) (file:line)`,
;; `ERROR in ...`, `expected:`/`  actual:` and the `Ran N tests containing M
;; assertions.` summary.
;;
;; Native Vars carry no metadata yet (#920), so tests live in the `registry` atom
;; instead of a `:test` Var key. `is` records the line of its own form and the
;; basename of `*file*` when it expands, in place of the JVM's stack-trace lookup.
;;
;; Differences from Clojure/JVM 1.12.5, all explicit:
;; - a namespace runs its tests in definition order; the JVM uses `ns-interns`
;;   hash order;
;; - an ERROR prints the exception class, message, `ex-data` and `Caused by:`
;;   chain, but no stack frames; its `(file:line)` is the `is` form (the JVM
;;   names the frame that threw), and an uncaught error names the `deftest` form;
;; - `(run-tests)` and `run-all-tests` run the namespaces that registered tests,
;;   because the runtime `*ns*` is always `user` (#1087); `(run-tests)` falls
;;   back to `*ns*` when none did; an unknown namespace runs no tests instead of
;;   throwing;
;; - `is` treats any list whose head is not a special form, a listed core macro or
;;   a Java member as a predicate call; the JVM asks whether the head resolves to
;;   a function Var;
;; - `use-fixtures` is a macro that records the fixtures of the namespace it
;;   expands in, because the runtime `*ns*` is `user` (#1087); the JVM's is a
;;   multimethod storing them in namespace metadata;
;; - there is no `report` multimethod or `assert-expr` yet (#1068);
;;   `*report-counters*` holds an atom, not a ref.
;; Exceptions thrown by a test are reported; an exception thrown by a fixture
;; propagates out of `run-tests`, as on the JVM.
(ns clojure.test
  (:require [clojure.string :as str]
            [clojure.template]))

(def ^:dynamic *testing-contexts*
  "Descriptions of the enclosing `testing` forms, innermost first."
  (list))

(def ^:dynamic *testing-vars*
  "Vars of the running tests, innermost first."
  (list))

(def ^:dynamic *report-counters*
  "Atom of the `:test`, `:pass`, `:fail` and `:error` counts of the running
  `test-ns`, or nil outside one."
  nil)

;; INVARIANT: `registry` holds one entry per defined test, in definition order:
;; {:ns ns-symbol :name symbol :var var :test fn :file path :line n}. A redefined
;; test replaces its entry in place, so reloading keeps the order.
(def registry
  "Atom of the registered test entries, in definition order."
  (atom []))

;; INVARIANT: `fixtures` maps a namespace symbol to `{:once [f...] :each [f...]}`;
;; `use-fixtures` replaces the vector of its kind.
(def fixtures
  "Atom of the fixtures each namespace registered with `use-fixtures`."
  (atom {}))

(def ^:private core-macros
  "Special forms and core macros that `is` evaluates as one value."
  '#{if do let let* fn fn* loop loop* quote var def try throw recur new set! .
     and or when when-not when-let when-some if-let if-some if-not cond condp case
     -> ->> some-> some->> cond-> cond->> as-> doto binding with-open letfn
     dotimes doseq for comment assert locking delay lazy-seq time with-out-str
     with-redefs ..})

(defn- same-test?
  "True when entries `a` and `b` name the same test."
  [a b]
  (and (= (:ns a) (:ns b)) (= (:name a) (:name b))))

(defn- upsert-entry
  "Returns `entries` with `entry` replacing the entry of the same test, or added."
  [entries entry]
  (if (some (fn [e] (same-test? e entry)) entries)
    (mapv (fn [e] (if (same-test? e entry) entry e)) entries)
    (conj entries entry)))

(defn register-test!
  "Records the test `entry` (`:ns`, `:name`, `:var`, `:test`, `:file`, `:line`)
  and returns its Var. Native-only: the JVM keeps the test fn in Var metadata."
  [entry]
  (swap! registry upsert-entry entry)
  (:var entry))

(defn- entry-of
  "Registered entry whose Var is `v`, or nil."
  [v]
  (some (fn [e] (when (= (:var e) v) e)) @registry))

(defn- ns-entries
  "Registered entries of namespace symbol `ns-sym`, in definition order."
  [ns-sym]
  (filterv (fn [e] (= (:ns e) ns-sym)) @registry))

(defn- tested-namespaces
  "Namespace symbols that registered tests, in first-registration order."
  []
  (distinct (map :ns @registry)))

(defn- ns-symbol
  "Symbol naming namespace `n`, given as a symbol or a namespace object."
  [n]
  (symbol (str n)))

(defn- file-name
  "Basename of the source `path`, as JVM stack frames name files."
  [path]
  (last (str/split (str path) #"/")))

(defn- inc-report-counter
  "Increments counter `kind` of the running `test-ns`, if any."
  [kind]
  (when *report-counters*
    (swap! *report-counters* update kind inc)))

(defn- testing-vars-str
  "The `(names) (file:line)` location printed after FAIL in and ERROR in."
  [site]
  (let [names (map (fn [v] (:name (entry-of v))) *testing-vars*)]
    (str (reverse names) " (" (file-name (:file site)) ":" (:line site) ")")))

(defn- print-context
  "Prints the location line, the testing contexts and the message of a report."
  [label site msg]
  (println (str "\n" label " in") (testing-vars-str site))
  (when (seq *testing-contexts*)
    (println (apply str (interpose " " (reverse *testing-contexts*)))))
  (when msg (println msg)))

(defn- print-throwable
  "Prints exception `e` as `class: message`, its `ex-data` and its causes."
  [e]
  (print (str (.getName (class e)) ": " (ex-message e)))
  (when-let [data (ex-data e)]
    (newline)
    (pr data))
  (newline)
  (when-let [cause (ex-cause e)]
    (print "Caused by: ")
    (print-throwable cause)))

(defn report-pass
  "Counts one passing assertion. Native-only helper of `is`."
  []
  (inc-report-counter :pass))

(defn report-fail
  "Counts and prints a failed assertion of `form` at `site`, with message `msg`
  and the `actual` value. Native-only helper of `is`."
  [site msg form actual]
  (inc-report-counter :fail)
  (print-context "FAIL" site msg)
  (println "expected:" (pr-str form))
  (println "  actual:" (pr-str actual)))

(defn report-error
  "Counts and prints assertion `form` at `site` that threw `actual`, with message
  `msg`. Native-only helper of `is`."
  [site msg form actual]
  (inc-report-counter :error)
  (print-context "ERROR" site msg)
  (println "expected:" (pr-str form))
  (print "  actual: ")
  (if (instance? Throwable actual)
    (print-throwable actual)
    (prn actual)))

(defn- host-symbol?
  "True when symbol `sym` names Java interop: `Class/member`, `.method` or
  `Class.`, which the JVM's `is` never treats as a predicate Var."
  [sym]
  (some? (re-find #"^([^/]*\.)?[A-Z][^./]*/.|^\.[^.]|[^./]\.$" (str sym))))

(defn- predicate-call?
  "True when `form` is a call whose head `is` applies as a predicate."
  [form]
  (and (seq? form)
       (symbol? (first form))
       (not (contains? core-macros (first form)))
       (not (host-symbol? (first form)))))

(defn- thrown-form
  "Expansion of `(thrown? class body...)`: passes when body throws `class`."
  [site msg form]
  (let [[_ klass & body] form]
    `(try ~@body
          (report-fail '~site ~msg '~form nil)
          (catch ~klass e#
            (report-pass)
            e#))))

(defn- thrown-with-msg-form
  "Expansion of `(thrown-with-msg? class re body...)`: also matches the message."
  [site msg form]
  (let [[_ klass re & body] form]
    `(try ~@body
          (report-fail '~site ~msg '~form nil)
          (catch ~klass e#
            (if (re-find ~re (str (ex-message e#)))
              (report-pass)
              (report-fail '~site ~msg '~form e#))
            e#))))

(defn- predicate-form
  "Expansion of a predicate call: the failure shows `(not (pred values...))`."
  [site msg form]
  (let [pred (first form)]
    `(let [values# (list ~@(rest form))
           result# (apply ~pred values#)]
       (if result#
         (report-pass)
         (report-fail '~site ~msg '~form (list '~'not (cons '~pred values#))))
       result#)))

(defn- value-form
  "Expansion of any other form: passes when its value is truthy."
  [site msg form]
  `(let [value# ~form]
     (if value#
       (report-pass)
       (report-fail '~site ~msg '~form value#))
     value#))

(defn- assertion-form
  "Expansion of `is` for `form`, without the surrounding error handler."
  [site msg form]
  (let [head (when (seq? form) (first form))]
    (cond
      (= 'thrown? head) (thrown-form site msg form)
      (= 'thrown-with-msg? head) (thrown-with-msg-form site msg form)
      (predicate-call? form) (predicate-form site msg form)
      :else (value-form site msg form))))

(defn- try-expr
  "Expansion of `is`: the assertion, with a thrown exception reported as an error."
  [site msg form]
  `(try
     ~(assertion-form site msg form)
     (catch Throwable t#
       (report-error '~site ~msg '~form t#)
       nil)))

(defmacro is
  "Asserts `form` and returns its value; counts and prints a failure or error.

  `(is (pred args...))` reports `(not (pred values...))` on failure.
  `(is (thrown? C body...))` passes when body throws an instance of `C` and
  returns it; `(is (thrown-with-msg? C re body...))` also requires `re-find` of
  `re` on the message. Any other form passes when truthy. The optional `msg` is
  printed with a failure. An exception from `form` is reported as an ERROR and
  `is` returns nil. Differences from the JVM: see the namespace header."
  ([form]
   (try-expr {:file *file* :line (:line (meta &form))} nil form))
  ([form msg]
   (try-expr {:file *file* :line (:line (meta &form))} msg form)))

(defn- are-shape?
  "True when the `args` of `are` fill whole rows of `argv`, or both are empty."
  [argv args]
  (or (and (empty? argv) (empty? args))
      (and (pos? (count argv))
           (pos? (count args))
           (zero? (mod (count args) (count argv))))))

(defmacro are
  "Asserts `expr` once per row of `args`: each group of `(count argv)` values is
  substituted for the symbols of `argv` by `clojure.template/do-template`, and
  each copy is an `is`. Returns nil. `(are [] expr)` asserts nothing. Throws
  IllegalArgumentException `The number of args doesn't match are's argv.` at
  expansion when `args` do not fill whole rows. As on the JVM, a failure
  reports the line of the `are` form."
  [argv expr & args]
  (if (are-shape? argv args)
    `(clojure.template/do-template ~argv (is ~expr) ~@args)
    (throw (IllegalArgumentException. "The number of args doesn't match are's argv."))))

(defmacro testing
  "Runs `body` with description `string` added to the failure context; returns
  the value of the last body form."
  [string & body]
  `(binding [*testing-contexts* (conj *testing-contexts* ~string)]
     ~@body))

(defn- registration
  "Expansion that registers `body` as the test of the Var named `test-name`,
  defined at `site` (`:file`, `:line`)."
  [test-name site body]
  `(register-test! {:ns '~(symbol (str *ns*))
                    :name '~test-name
                    :var (var ~test-name)
                    :test (fn [] ~@body)
                    :file ~(:file site)
                    :line ~(:line site)}))

(defn- test-definition
  "Expansion of `deftest` for the Var symbol `test-name`, possibly private."
  [test-name site body]
  `(do
     (def ~test-name (fn [] (test-var (var ~test-name))))
     ~(registration test-name site body)))

(defmacro deftest
  "Defines `test-name` as a test: a zero-argument fn that runs `body` through
  `test-var`, registered for `test-ns`. Returns the Var. Registration replaces a
  test of the same name and keeps its position."
  [test-name & body]
  (test-definition test-name {:file *file* :line (:line (meta &form))} body))

(defmacro deftest-
  "Like `deftest`, but defines a private Var."
  [test-name & body]
  (test-definition (with-meta test-name {:private true})
                   {:file *file* :line (:line (meta &form))}
                   body))

(defmacro with-test
  "Evaluates `definition`, a `def`/`defn` form, and registers `body` as the test
  of the Var it defines; returns the Var."
  [definition & body]
  `(do
     ~definition
     ~(registration (second definition)
                    {:file *file* :line (:line (meta &form))}
                    body)))

(defn- uncaught-error
  "Reports exception `e` that escaped the test of `entry`."
  [entry e]
  (report-error entry "Uncaught exception, not in assertion." nil e))

(defn- run-entry
  "Runs the test of `entry` once, counting it; an escaping exception is an error."
  [entry]
  (binding [*testing-vars* (conj *testing-vars* (:var entry))]
    (inc-report-counter :test)
    (try
      ((:test entry))
      (catch Throwable e
        (uncaught-error entry e)))
    nil))

(defn test-var
  "Runs the registered test of Var `v`, if any, counting and reporting it in the
  running `test-ns`. Returns nil; an exception from the test is reported."
  [v]
  (when-let [entry (entry-of v)]
    (run-entry entry)))

(defn- default-fixture
  "The fixture that only runs the test fn `f`."
  [f]
  (f))

(defn compose-fixtures
  "Returns a fixture that runs fixture `f1` around fixture `f2` around the test
  fn it receives; the result is `f1`'s."
  [f1 f2]
  (fn [g] (f1 (fn [] (f2 g)))))

(defn join-fixtures
  "Composes the fixtures of `fixture-fns` in order into one fixture; an empty
  collection gives the fixture that only runs the test fn."
  [fixture-fns]
  (reduce compose-fixtures default-fixture fixture-fns))

(defn register-fixtures!
  "Replaces the `kind` fixtures of namespace symbol `ns-sym` with the vector
  `fixture-fns` and returns the fixtures map. `kind` is `:once` or `:each`;
  any other kind throws the JVM's IllegalArgumentException. Native-only helper
  of `use-fixtures`."
  [ns-sym kind fixture-fns]
  (when-not (contains? #{:once :each} kind)
    (throw (IllegalArgumentException.
            (str "No method in multimethod 'use-fixtures' for dispatch value: " kind))))
  (swap! fixtures assoc-in [ns-sym kind] fixture-fns))

(defmacro use-fixtures
  "Makes `fixture-fns` the `:once` fixtures (run once around all the tests of
  this namespace) or the `:each` fixtures (run around every test) of the
  namespace it expands in. A fixture takes the test fn and calls it. A later
  call replaces the fixtures of its kind."
  [kind & fixture-fns]
  `(register-fixtures! '~(symbol (str *ns*)) ~kind [~@fixture-fns]))

(defn- fixture-of
  "The joined `kind` fixtures of namespace symbol `ns-sym`."
  [ns-sym kind]
  (join-fixtures (get-in @fixtures [ns-sym kind])))

(defn- run-with-fixtures
  "Runs the registered `entries` of namespace `ns-sym` inside its `:once`
  fixture, each inside its `:each` fixture."
  [ns-sym entries]
  (let [each (fixture-of ns-sym :each)]
    ((fixture-of ns-sym :once)
     (fn []
       (doseq [entry entries]
         (each (fn [] (run-entry entry))))))))

(defn- by-namespace
  "The entries of `vars`' registered tests grouped by namespace, in order of
  first appearance, as `[ns-sym entries]` pairs."
  [vars]
  (let [entries (keep entry-of vars)]
    (map (fn [ns-sym] [ns-sym (filter (fn [e] (= ns-sym (:ns e))) entries)])
         (distinct (map :ns entries)))))

(defn test-vars
  "Runs the registered tests of the Vars in `vars`, in order, grouped by
  namespace inside its `:once` and `:each` fixtures. Returns nil; an exception
  from a fixture propagates."
  [vars]
  (doseq [[ns-sym entries] (by-namespace vars)]
    (run-with-fixtures ns-sym entries)))

(defn test-ns
  "Prints `Testing ns`, runs the tests of namespace `ns-ref` (a symbol or
  namespace) in definition order inside its fixtures and returns the
  `{:test :pass :fail :error}` counts. An unknown namespace runs no tests."
  [ns-ref]
  (let [ns-sym (ns-symbol ns-ref)]
    (binding [*report-counters* (atom {:test 0 :pass 0 :fail 0 :error 0})]
      (println (str "\nTesting " ns-sym))
      (run-with-fixtures ns-sym (ns-entries ns-sym))
      @*report-counters*)))

(defn- print-summary
  "Prints the `Ran ...` and `... failures, ... errors.` summary lines."
  [summary]
  (println "\nRan" (:test summary) "tests containing"
           (+ (:pass summary) (:fail summary) (:error summary)) "assertions.")
  (println (:fail summary) "failures," (:error summary) "errors."))

(defn- run-namespaces
  "Runs `test-ns` on each of `namespaces`, prints and returns the summary."
  [namespaces]
  (let [counts (map test-ns namespaces)
        summary (assoc (apply merge-with + {:test 0 :pass 0 :fail 0 :error 0} counts)
                       :type :summary)]
    (print-summary summary)
    summary))

(defn run-tests
  "Runs `test-ns` on each of `namespaces`, prints the summary and returns the
  total counts with `:type :summary`. With no argument it runs the namespaces
  that registered tests, or `*ns*` when none did (the JVM always runs `*ns*`)."
  ([] (run-namespaces (or (seq (tested-namespaces)) [*ns*])))
  ([& namespaces] (run-namespaces namespaces)))

(defn run-all-tests
  "Runs the namespaces that registered tests, or those whose name matches `re`
  with `re-matches`, as `run-tests` does. The JVM scans every loaded namespace."
  ([] (run-tests))
  ([re]
   (run-namespaces (filter (fn [n] (re-matches re (str n))) (tested-namespaces)))))

(defn successful?
  "True when `summary` counts no failure and no error."
  [summary]
  (and (zero? (:fail summary 0)) (zero? (:error summary 0))))
