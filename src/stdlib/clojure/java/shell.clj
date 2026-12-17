;; Compiler-owned native `clojure.java.shell` namespace (#993).
;;
;; Required namespaces and qualified references load this module offline. `sh`
;; runs a child process through the runtime primitive `__cljn-process-run`
;; (runtime/170_process.c), which feeds `:in`, waits for the exit, and returns
;; the captured output. A program that cannot start throws
;; java.io.IOException with the JVM's `Cannot run program` text. Unsupported
;; options throw `{:kind :unsupported}`; invalid arguments `{:kind :invalid-input}`.
;; `*sh-dir*`, `*sh-env*`, `with-sh-dir` and `with-sh-env` are not provided.
(ns clojure.java.shell)

(defn- invalid-input
  "Throws a catchable invalid-input error for `operation`."
  [operation]
  (throw (ex-info "entrada inválida em clojure.java.shell"
                  {:kind :invalid-input :operation operation})))

(defn- unsupported
  "Throws an explicit unsupported-option error for `option`."
  [option]
  (throw (ex-info "opção não suportada pelo clojure.java.shell nativo"
                  {:kind :unsupported :operation option})))

(defn- split-args
  "Returns `[command options]` for the arguments of `sh`: the strings before
  the first keyword, then a map of the keyword/value pairs after it."
  [args]
  (let [[command options] (split-with string? args)]
    (when (or (empty? command) (odd? (count options)))
      (invalid-input :sh))
    [(vec command) (apply hash-map options)]))

(defn- env-strings
  "Returns the `NAME=value` strings of environment map `env`, naming keyword
  and symbol keys by `name`, or nil to inherit the environment."
  [env]
  (cond
    (nil? env) nil
    (map? env) (mapv (fn [[k v]] (str (if (string? k) k (name k)) "=" v)) env)
    :else (unsupported :env)))

(defn- check-options
  "Returns `options` after rejecting values the native runtime cannot honor:
  `:in` other than a string, `:dir` other than a string, and encodings other
  than UTF-8."
  [options]
  (let [{:keys [in dir in-enc out-enc]} options]
    (when-not (or (nil? in) (string? in)) (unsupported :in))
    (when-not (or (nil? dir) (string? dir)) (unsupported :dir))
    (when-not (contains? #{nil "UTF-8"} in-enc) (unsupported :in-enc))
    (when-not (contains? #{nil "UTF-8"} out-enc) (unsupported :out-enc))
    options))

(defn- start-failure
  "Throws the IOException of a program `command` that could not start in
  directory `dir` (nil for the current one), with the runtime's `error=N,
  <message>` text, as ProcessBuilder.start words it."
  [command dir detail]
  (throw (java.io.IOException.
          (str "Cannot run program \"" (first command) "\""
               (when dir (str " (in directory \"" dir "\")"))
               ": " detail))))

(defn sh
  "Runs the program and arguments given as leading strings, waits for it to
  exit, and returns `{:exit code :out text :err text}`, as on the JVM.

  Options after the strings: `:in`, a string fed to the program's stdin (stdin
  is closed at once without it); `:dir`, the working directory; `:env`, a map
  that replaces the whole environment; `:in-enc` and `:out-enc`, only
  \"UTF-8\". Eager and blocking: the output is buffered in memory. A program
  killed by a signal exits with 128 plus the signal. A program that cannot
  start throws java.io.IOException `Cannot run program ...`. Unlike the JVM,
  `:in` accepts only a string, `:out-enc :bytes` is unsupported
  (`{:kind :unsupported}`), and `*sh-dir*`/`*sh-env*` do not exist."
  [& args]
  (let [[command options] (split-args args)
        {:keys [in dir env]} (check-options options)
        result (__cljn-process-run command [in dir (env-strings env)])]
    (if (string? result)
      (start-failure command dir result)
      {:exit (nth result 0) :out (nth result 1) :err (nth result 2)})))
