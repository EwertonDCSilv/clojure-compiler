;; Compiler-owned native `clojure.main` namespace (#1219).
;;
;; Required namespaces and qualified references load this module offline. It
;; provides the error-reporting half of `clojure.main`: `demunge`,
;; `root-cause`, `stack-element-str`, `ex-triage`, `ex-str`, `err->msg` and
;; `repl-caught`, which turn a Throwable into the messages the JVM REPL
;; prints. `ex-triage` and `ex-str` are pure functions of their maps and give
;; the JVM's results for the same input.
;;
;; Differences from Clojure/JVM 1.12.5, all explicit:
;; - `Throwable->map` of a native exception has an empty `:trace`, so
;;   `err->msg` reports no function symbol and line 1 of `REPL`;
;; - a `:clojure.error/spec` explanation prints as the `explain-data` map,
;;   since `clojure.spec.alpha` is not embedded;
;; - the REPL itself (`repl`, `main`, `load-script`, `with-bindings`) is not
;;   provided.
(ns clojure.main
  (:require [clojure.string :as str]))

(defn- demunge-segment
  "`segment` with each munged character name replaced by its character."
  [segment]
  (let [names (sort-by (comp - count key)
                       (into {} (map (fn [[c n]] [n (str c)]) clojure.lang.Compiler/CHAR_MAP)))]
    (loop [rest-text segment out ""]
      (if (empty? rest-text)
        out
        (if-let [[munged plain] (first (filter #(str/starts-with? rest-text (key %)) names))]
          (recur (subs rest-text (count munged)) (str out plain))
          (recur (subs rest-text 1) (str out (first rest-text))))))))

(defn demunge
  "The readable `ns/fn` name of the munged class name `fn-name`, as in a stack
  trace element: `$` separates names and munged characters are restored."
  [fn-name]
  (str/join "/" (map demunge-segment (str/split (str fn-name) #"\$"))))

(defn root-cause
  "The initial cause of `t`: the last Throwable of its cause chain."
  [t]
  (if-let [cause (.getCause t)]
    (recur cause)
    t))

(defn stack-element-str
  "A string for the StackTraceElement `el`: the demunged class of a Clojure
  frame, or `class.method`, followed by ` (file:line)`."
  [el]
  (let [file (.getFileName el)
        clojure-fn? (and file (or (str/ends-with? file ".clj")
                                  (str/ends-with? file ".cljc")
                                  (= file "NO_SOURCE_FILE")))]
    (str (if clojure-fn?
           (demunge (.getClassName el))
           (str (.getClassName el) "." (.getMethodName el)))
         " (" file ":" (.getLineNumber el) ")")))

(def ^:private core-namespaces
  "The namespaces whose frames `ex-triage` skips to find the user's frame."
  #{"clojure.core" "clojure.core.reducers" "clojure.core.protocols" "clojure.data"
    "clojure.datafy" "clojure.edn" "clojure.instant" "clojure.java.io" "clojure.main"
    "clojure.pprint" "clojure.reflect" "clojure.repl" "clojure.set" "clojure.spec.alpha"
    "clojure.spec.gen.alpha" "clojure.spec.test.alpha" "clojure.string" "clojure.template"
    "clojure.uuid" "clojure.walk" "clojure.xml" "clojure.zip"})

(defn- core-class?
  "Whether the class name `class-name` belongs to Clojure itself."
  [class-name]
  (and (some? class-name)
       (or (str/starts-with? class-name "clojure.lang.")
           (contains? core-namespaces (second (re-find #"^([^$]+)\$" class-name))))))

(defn- file-name
  "The last path segment of `path`, or nil."
  [path]
  (when path (last (str/split path #"[/\\]"))))

(defn- java-loc->source
  "The source symbol of the class `clazz` and method `method` of a trace
  element: `ns/fn` for a Clojure function, `class/method` otherwise."
  [clazz method]
  (if (#{'invoke 'invokeStatic} (symbol (name method)))
    (let [[ns-name fn-name & nested] (->> (str/split (str clazz) #"\$")
                                          (map demunge-segment)
                                          (map #(str/replace % #"--.*$" "")))]
      (symbol ns-name (str/join "$" (cons fn-name nested))))
    (symbol (name clazz) (name method))))

(defn- file-path
  "`path` relative to the working directory when it lies below it."
  [path]
  (when path
    (let [cwd (str (System/getProperty "user.dir") "/")]
      (if (str/starts-with? path cwd) (subs path (count cwd)) path))))

(defn- no-source?
  "Whether `source` is one of the placeholders for a missing source file."
  [source]
  (contains? #{"NO_SOURCE_FILE" "NO_SOURCE_PATH"} source))

(defn- with-source
  "`data` with the file name and path of `source`, unless it is a placeholder."
  [data source]
  (cond-> data
    source (assoc :clojure.error/source (file-name source) :clojure.error/path (file-path source))
    (no-source? source) (dissoc :clojure.error/source :clojure.error/path)))

(defn- triage-read
  "The triage of a `:read-source` error."
  [via top-data source message]
  (cond-> (with-source (merge (-> via second :data) top-data) source)
    message (assoc :clojure.error/cause message)))

(defn- triage-compile
  "The triage of a compilation or macroexpansion error."
  [top-data source {:keys [type message data]} problems]
  (cond-> (with-source top-data source)
    type (assoc :clojure.error/class type)
    message (assoc :clojure.error/cause message)
    problems (assoc :clojure.error/spec data)))

(defn- triage-eval-result
  "The triage of an error while reading or printing an evaluation result."
  [top-data trace {:keys [type message]}]
  (let [[source method file line] (first trace)]
    (cond-> top-data
      line (assoc :clojure.error/line line)
      file (assoc :clojure.error/source file)
      (and source method) (assoc :clojure.error/symbol (java-loc->source source method))
      type (assoc :clojure.error/class type)
      message (assoc :clojure.error/cause message))))

(defn- triage-execution
  "The triage of a runtime error, located at the first non-core frame."
  [trace {:keys [type message data]}]
  (let [{problems :clojure.spec.alpha/problems spec-fn :clojure.spec.alpha/fn
         caller :clojure.spec.test.alpha/caller} data
        [source method file line] (first (drop-while #(core-class? (name (first %))) trace))
        file (first (remove #(or (nil? %) (no-source? %)) [(:file caller) file]))
        err-line (or (:line caller) line)]
    (cond-> {:clojure.error/class type}
      err-line (assoc :clojure.error/line err-line)
      message (assoc :clojure.error/cause message)
      (or spec-fn (and source method))
      (assoc :clojure.error/symbol (or spec-fn (java-loc->source source method)))
      file (assoc :clojure.error/source file)
      problems (assoc :clojure.error/spec data))))

(defn ex-triage
  "The `:clojure.error/*` analysis of the phase, class, cause and location of
  the error described by `datafied-throwable`, a `Throwable->map` result. The
  phase defaults to `:execution`. Pure: equal maps give the JVM's results."
  [datafied-throwable]
  (let [{:keys [via trace phase] :or {phase :execution}} datafied-throwable
        cause (last via)
        top-data (:data (first via))
        source (:clojure.error/source top-data)
        problems (get-in cause [:data :clojure.spec.alpha/problems])]
    (assoc (case phase
             :read-source (triage-read via top-data source (:message cause))
             (:compile-syntax-check :compilation :macro-syntax-check :macroexpansion)
             (triage-compile top-data source cause problems)
             (:read-eval-result :print-eval-result) (triage-eval-result top-data trace cause)
             :execution (triage-execution trace cause))
           :clojure.error/phase phase)))

(defn- simple-class-name
  "The unqualified name of the class symbol or string `class`, or nil."
  [class]
  (when class
    (let [class-name (name class)]
      (or (re-find #"[^.]+$" class-name) class-name))))

(defn- cause-type
  "The ` (Class)` suffix of a message, omitted for plain exceptions."
  [class]
  (let [simple (simple-class-name class)]
    (if (contains? #{"Exception" "RuntimeException"} simple) "" (str " (" simple ")"))))

(defn- symbol-prefix
  "`symbol` followed by a space, or the empty string."
  [symbol]
  (if symbol (str symbol " ") ""))

(defn ex-str
  "The message for the triage map `triage-data` (an `ex-triage` result): a
  first line naming the phase and location, then the cause, each line ended
  by a newline. A spec explanation prints as its `explain-data` map."
  [{:clojure.error/keys [phase source path line column symbol class cause spec]}]
  (let [loc (str (or path source "REPL") ":" (or line 1) (if column (str ":" column) ""))
        kind (cause-type class)
        at (symbol-prefix symbol)]
    (case phase
      :read-source (str "Syntax error reading source at (" loc ").\n" cause "\n")
      :macro-syntax-check (str "Syntax error macroexpanding " at "at (" loc ").\n"
                               (if spec (str (pr-str spec) "\n") (str cause "\n")))
      :macroexpansion (str "Unexpected error" kind " macroexpanding " at "at (" loc ").\n" cause "\n")
      :compile-syntax-check (str "Syntax error" kind " compiling " at "at (" loc ").\n" cause "\n")
      :compilation (str "Unexpected error" kind " compiling " at "at (" loc ").\n" cause "\n")
      :read-eval-result (str "Error reading eval result" kind " at " symbol " (" loc ").\n" cause "\n")
      :print-eval-result (str "Error printing return value" kind " at " symbol " (" loc ").\n" cause "\n")
      :execution (if spec
                   (str "Execution error - invalid arguments to " symbol " at (" loc ").\n" (str (pr-str spec) "\n"))
                   (str "Execution error" kind " at " at "(" loc ").\n" cause "\n")))))

(defn err->msg
  "The REPL message of the Throwable `e`: `ex-str` of the `ex-triage` of its
  `Throwable->map`. Natively the trace is empty, so no frame is named."
  [e]
  (-> e Throwable->map ex-triage ex-str))

(defn repl-caught
  "Prints the [[err->msg]] message of `e` to `*err*` and flushes it; the
  REPL's default `:caught` hook. Returns nil."
  [e]
  (binding [*out* *err*]
    (print (err->msg e))
    (flush)))
