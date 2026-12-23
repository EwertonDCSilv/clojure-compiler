;; Compiler-owned native `clojure.stacktrace` namespace (#1219).
;;
;; Required namespaces and qualified references load this module offline. The
;; functions print the class, message, `ex-data` and cause chain of a
;; Throwable to `*out*`, in the layout of Clojure/JVM 1.12.5.
;;
;; Differences from Clojure/JVM 1.12.5, all explicit:
;; - native exceptions carry no stack frames (`.getStackTrace` is empty), so
;;   every trace prints ` at [empty stack trace]`; `StackTraceElement`
;;   values built by library code still print through `print-trace-element`;
;; - `e`, which reads the REPL's `*e`, is not provided.
(ns clojure.stacktrace)

(defn root-cause
  "The last Throwable of the cause chain of `tr`, or `tr` itself when it has no
  cause."
  [tr]
  (if-let [cause (.getCause tr)]
    (recur cause)
    tr))

(defn- clojure-fn-name
  "The `ns/fn` name of the munged class `class-name` of a Clojure function
  invoked through `invoke`, or nil for any other frame."
  [class-name method]
  (when (= "invoke" method)
    (when-let [[_ ns-name fn-name] (re-matches #"^([A-Za-z0-9_.-]+)\$(\w+)__\d+$" class-name)]
      (str ns-name "/" fn-name))))

(defn print-trace-element
  "Prints one StackTraceElement `e` as `ns/fn (file:line)` for a Clojure
  function frame, or as `class.method (file:line)` otherwise. Returns nil."
  [e]
  (let [class-name (str (.getClassName e))
        method (.getMethodName e)]
    (print (or (clojure-fn-name class-name method) (str class-name "." method)))
    (print (str " (" (or (.getFileName e) "") ":" (.getLineNumber e) ")"))))

(defn print-throwable
  "Prints the class name and message of `tr` as `class: message`, then its
  `ex-data` map on a new line when it has one. Returns nil."
  [tr]
  (print (str (.getName (class tr)) ": " (.getMessage tr)))
  (when-let [info (ex-data tr)]
    (newline)
    (pr info)))

(defn print-stack-trace
  "Prints `tr` with [[print-throwable]] and up to `n` of its frames (all when
  `n` is nil), without its causes. Natively the trace is always empty."
  ([tr] (print-stack-trace tr nil))
  ([tr n]
   (let [frames (seq (.getStackTrace tr))]
     (print-throwable tr)
     (newline)
     (print " at ")
     (if-let [frame (first frames)]
       (print-trace-element frame)
       (print "[empty stack trace]"))
     (newline)
     (doseq [frame (if (nil? n) (rest frames) (take (dec n) (rest frames)))]
       (print "    ")
       (print-trace-element frame)
       (newline)))))

(defn print-cause-trace
  "Prints `tr` like [[print-stack-trace]], then each cause in its chain
  after `Caused by: `."
  ([tr] (print-cause-trace tr nil))
  ([tr n]
   (print-stack-trace tr n)
   (when-let [cause (.getCause tr)]
     (print "Caused by: ")
     (recur cause n))))
