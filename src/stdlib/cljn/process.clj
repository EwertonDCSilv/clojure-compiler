;; Compiler-owned native process namespace (issue #103).
;;
;; Always-available sugar like `cljn.io`: a qualified reference to
;; `cljn.process/getenv` auto-loads this module. Invalid input throws a
;; `{:kind :invalid-input}` data map.
(ns cljn.process)

(defn- fail
  "Throws the stable invalid-input payload used by this native subset."
  []
  (throw {:kind :invalid-input}))

(defn getenv
  "Returns the value of environment variable `name`, or nil when unset."
  [name]
  (if (string? name) (clojure.core/getenv name) (fail)))

(defn cwd
  "Returns the process working directory as a `cljn.io` path value, so it composes
  with the path-algebra functions. Any argument is rejected with `:invalid-input`."
  [& args]
  (if (empty? args) (cljn.io/path (process-cwd)) (fail)))

(defn environment
  "Returns an immutable map of every environment variable name to its value. Any
  argument is rejected with `:invalid-input`."
  [& args]
  (if (empty? args) (process-environment) (fail)))

(defn stop-handler!
  "Installs the SIGINT/SIGTERM handler and returns nil. Afterwards those signals no
  longer terminate the process: they set the stop request that `stop-requested?`
  reports, so a worker loop can leave through its normal path and run its
  `finally` and `with-open` cleanup. Idempotent. Unlike the JVM, there is no
  shutdown-hook mechanism, and a signal that arrives during a blocking call is
  seen only when the call returns. Any argument is rejected with `:invalid-input`."
  [& args]
  (if (empty? args) (process-stop-handler!) (fail)))

(defn stop-requested?
  "Returns true once SIGINT or SIGTERM arrived after the handler was installed by
  `stop-handler!` or by opening the native HTTP server, or after `http-server-stop`;
  false otherwise. Reads an atomic flag without allocating. Any argument is
  rejected with `:invalid-input`."
  [& args]
  (if (empty? args) (process-stop-requested?) (fail)))
