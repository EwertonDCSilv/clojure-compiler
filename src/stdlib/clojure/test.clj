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
;; - `report` maps of `:begin-test-ns`/`:end-test-ns` carry the namespace symbol
;;   in `:ns`, not a Namespace; `do-report` takes the `:file` and `:line` of a
;;   `:fail` or `:error` from the `is` form or the running `deftest` instead of a
;;   stack frame;
;; - `assert-expr` dispatches at expansion time: a `defmethod` of it in another
;;   namespace reaches later `is` forms through the expander (#1091);
;; - `*report-counters*` holds an atom, not a ref.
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
  `test-ns`, or nil outside one. The JVM holds a ref."
  nil)

(def ^:dynamic *initial-report-counters*
  "The counts each `test-ns` starts from."
  {:test 0 :pass 0 :fail 0 :error 0})

(def ^:dynamic *assertion-site*
  "The `{:file :line}` of the running `is` form, or nil. Native-only: the JVM
  reads the site of a report from the stack trace."
  nil)

(def ^:dynamic *test-out*
  "The writer `with-test-out` binds `*out*` to: the program's `*out*` at load."
  *out*)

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

;; Reporting: `is`, `test-var`, `test-ns` and `run-tests` call `do-report`, which
;; dispatches on `:type` through the `report` multimethod. A user `defmethod` of
;; `report` replaces a built-in method or adds a type.

(defn inc-report-counter
  "Increments counter `kind` of the running `test-ns`, counting from 0 for a new
  kind, and returns the new counts; returns nil outside a `test-ns`."
  [kind]
  (when *report-counters*
    (swap! *report-counters* update kind (fnil inc 0))))

(defmacro with-test-out
  "Evaluates `body` with `*out*` bound to `*test-out*` and returns its last value."
  [& body]
  `(binding [*out* *test-out*]
     ~@body))

(defn testing-vars-str
  "The `(names) (file:line)` location of report `m`: the names of the running
  tests, outermost first, and the `:file` and `:line` of `m`."
  [m]
  (let [names (map (fn [v] (:name (entry-of v))) *testing-vars*)]
    (str (reverse names) " (" (:file m) ":" (:line m) ")")))

(defn testing-contexts-str
  "The descriptions of the enclosing `testing` forms, outermost first, joined
  by spaces."
  []
  (apply str (interpose " " (reverse *testing-contexts*))))

(defn- running-site
  "The `:file` and `:line` of the innermost running test, or an empty map."
  []
  (select-keys (entry-of (first *testing-vars*)) [:file :line]))

(defn- located
  "Report `m` with the site keys first, defaulting to the running `is` form's
  site, else the running test's, and `:file` reduced to the basename JVM stack
  frames print."
  [m]
  (let [site (or *assertion-site* (running-site))
        m (merge site (select-keys m [:file :line]) m)]
    (if (contains? m :file) (update m :file file-name) m)))

(defmulti report
  "Prints and counts test event `m`, dispatched on its `:type`: `:pass`,
  `:fail`, `:error`, `:summary`, `:begin-test-ns`, `:end-test-ns`,
  `:begin-test-var` and `:end-test-var`; any other type prints `m`. Returns nil."
  :type)

(defn do-report
  "Calls `report` on `m`; a `:fail` or `:error` report gets the `:file` and
  `:line` of the running `is` form, or of the running test, when it has none.
  The JVM reads them from the stack trace instead."
  [m]
  (report (if (contains? #{:fail :error} (:type m)) (located m) m)))

(defn- print-location
  "Prints the `label in` location line, the testing contexts and the message of
  report `m`."
  [label m]
  (println (str "\n" label " in") (testing-vars-str m))
  (when (seq *testing-contexts*)
    (println (testing-contexts-str)))
  (when-let [message (:message m)]
    (println message)))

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

(defmethod report :default [m]
  (with-test-out (prn m)))

(defmethod report :pass [_m]
  (with-test-out (inc-report-counter :pass)))

(defmethod report :fail [m]
  (with-test-out
    (inc-report-counter :fail)
    (print-location "FAIL" m)
    (println "expected:" (pr-str (:expected m)))
    (println "  actual:" (pr-str (:actual m)))))

(defmethod report :error [m]
  (with-test-out
    (inc-report-counter :error)
    (print-location "ERROR" m)
    (println "expected:" (pr-str (:expected m)))
    (print "  actual: ")
    (if (instance? Throwable (:actual m))
      (print-throwable (:actual m))
      (prn (:actual m)))))

(defmethod report :summary [m]
  (with-test-out
    (println "\nRan" (:test m) "tests containing"
             (+ (:pass m) (:fail m) (:error m)) "assertions.")
    (println (:fail m) "failures," (:error m) "errors.")))

(defmethod report :begin-test-ns [m]
  (with-test-out (println "\nTesting" (ns-name (:ns m)))))

(defmethod report :end-test-ns [_m] nil)

(defmethod report :begin-test-var [_m] nil)

(defmethod report :end-test-var [_m] nil)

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

(defn- report-form
  "Form of the `do-report` call of `is` with message `msg` for `form`, with
  report type `kind` and `actual`, the form of its actual value."
  [kind msg form actual]
  `(do-report {:type ~kind :message ~msg :expected '~form :actual ~actual}))

(defn- thrown-form
  "Expansion of `(thrown? class body...)`: passes when body throws `class`."
  [msg form]
  (let [[_ klass & body] form
        e (gensym "e")]
    `(try ~@body
          ~(report-form :fail msg form nil)
          (catch ~klass ~e
            ~(report-form :pass msg form e)
            ~e))))

(defn- thrown-with-msg-form
  "Expansion of `(thrown-with-msg? class re body...)`: also matches the message."
  [msg form]
  (let [[_ klass re & body] form
        e (gensym "e")]
    `(try ~@body
          ~(report-form :fail msg form nil)
          (catch ~klass ~e
            (if (re-find ~re (str (ex-message ~e)))
              ~(report-form :pass msg form e)
              ~(report-form :fail msg form e))
            ~e))))

(defn- predicate-form
  "Expansion of a predicate call: the failure shows `(not (pred values...))`."
  [msg form]
  (let [pred (first form)
        values (gensym "values")
        result (gensym "result")]
    `(let [~values (list ~@(rest form))
           ~result (apply ~pred ~values)]
       (if ~result
         ~(report-form :pass msg form `(cons ~pred ~values))
         ~(report-form :fail msg form `(list '~'not (cons '~pred ~values))))
       ~result)))

(defn- value-form
  "Expansion of any other form: passes when its value is truthy."
  [msg form]
  (let [value (gensym "value")]
    `(let [~value ~form]
       (if ~value
         ~(report-form :pass msg form value)
         ~(report-form :fail msg form value))
       ~value)))

(defmulti assert-expr
  "Returns the code that asserts `form`, reports through `do-report` with
  message `msg` and yields the value of `form`. Called by `is` at expansion
  time and dispatched on the head symbol of `form` as written, `:always-fail`
  for nil or `:default` for any other non-list. Built-in methods cover
  `thrown?`, `thrown-with-msg?`, nil and, by default, predicate calls and plain
  values. A `defmethod` in any namespace that requires `clojure.test` adds a
  form for the `is` forms expanded after it."
  (fn [_msg form]
    (cond
      (nil? form) :always-fail
      (seq? form) (first form)
      :else :default)))

(defmethod assert-expr :always-fail [msg _form]
  `(do-report {:type :fail :message ~msg}))

(defmethod assert-expr :default [msg form]
  (if (predicate-call? form)
    (predicate-form msg form)
    (value-form msg form)))

(defmethod assert-expr 'thrown? [msg form]
  (thrown-form msg form))

(defmethod assert-expr 'thrown-with-msg? [msg form]
  (thrown-with-msg-form msg form))

(defn- try-expr
  "Expansion of `is` at `site`: the assertion, with a thrown exception reported
  as an error, while `*assertion-site*` names the site for `do-report`."
  [site msg form]
  (let [t (gensym "t")]
    `(binding [*assertion-site* '~site]
       (try
         ~(assert-expr msg form)
         (catch Throwable ~t
           ~(report-form :error msg form t)
           nil)))))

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

(defn- call-test
  "Calls the test fn of `entry`; an escaping exception is reported as an error."
  [entry]
  (try
    ((:test entry))
    (catch Throwable e
      (do-report {:type :error :message "Uncaught exception, not in assertion."
                  :expected nil :actual e}))))

(defn- run-entry
  "Runs the test of `entry` once between its `:begin-test-var` and
  `:end-test-var` reports, counting it."
  [entry]
  (binding [*testing-vars* (conj *testing-vars* (:var entry))]
    (do-report {:type :begin-test-var :var (:var entry)})
    (inc-report-counter :test)
    (call-test entry)
    (do-report {:type :end-test-var :var (:var entry)})))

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
  "Runs the tests of namespace `ns-ref` (a symbol or namespace) in definition
  order inside its fixtures, between `:begin-test-ns` (which prints `Testing
  ns`) and `:end-test-ns` reports, and returns the counts, starting from
  `*initial-report-counters*`. An unknown namespace runs no tests."
  [ns-ref]
  (let [ns-sym (ns-symbol ns-ref)]
    (binding [*report-counters* (atom *initial-report-counters*)]
      (do-report {:type :begin-test-ns :ns ns-sym})
      (run-with-fixtures ns-sym (ns-entries ns-sym))
      (do-report {:type :end-test-ns :ns ns-sym})
      @*report-counters*)))

(defn- run-namespaces
  "Runs `test-ns` on each of `namespaces`, reports the `:summary` and returns it."
  [namespaces]
  (let [counts (map test-ns namespaces)
        summary (assoc (apply merge-with + *initial-report-counters* counts)
                       :type :summary)]
    (do-report summary)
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
