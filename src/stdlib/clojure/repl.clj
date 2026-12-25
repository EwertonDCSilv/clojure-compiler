;; Compiler-owned native `clojure.repl` namespace (#1219).
;;
;; Required namespaces and qualified references load this module offline. It
;; provides the non-interactive part of `clojure.repl`: `demunge`,
;; `root-cause`, `stack-element-str` (shared with `clojure.main`), `pst`,
;; `dir-fn`, `dir` and `doc` over Var metadata.
;;
;; Differences from Clojure/JVM 1.12.5, all explicit:
;; - native exceptions carry no stack frames, so `pst` prints the exception
;;   line and its causes only;
;; - `pst` without an exception reads no `*e` and prints nothing;
;; - `doc` prints the name and whatever `:arglists`, `:macro` and `:doc` the
;;   Var's metadata holds; native Vars do not carry them yet (#920), and a
;;   macro, which has no runtime Var, prints nothing. Special forms,
;;   namespaces and specs are not documented;
;; - `apropos`, `find-doc`, `source` and the break handlers are not provided,
;;   since the native runtime cannot enumerate namespaces or read sources.
(ns clojure.repl
  (:require [clojure.main :as main]))

(defn demunge
  "The readable `ns/fn` name of the munged class name `fn-name`; see
  `clojure.main/demunge`."
  [fn-name]
  (main/demunge fn-name))

(defn root-cause
  "The initial cause of `t`: the last Throwable of its cause chain."
  [t]
  (main/root-cause t))

(defn stack-element-str
  "A string for the StackTraceElement `el`; see `clojure.main/stack-element-str`."
  [el]
  (main/stack-element-str el))

(def ^:private compiler-phases
  "The `:clojure.error/phase` values of errors raised before execution."
  #{:read-source :macro-syntax-check :macroexpansion :compile-syntax-check :compilation})

(defn- exception-line
  "The first `pst` line of `e`: its simple class name, message and `ex-data`."
  [e]
  (str (.getSimpleName (class e)) " " (.getMessage e)
       (when-let [info (ex-data e)] (str " " (pr-str info)))))

(defn- frames
  "Up to `depth` frames of `e` outside the generic function classes."
  [e depth]
  (take depth (remove #(#{"clojure.lang.RestFn" "clojure.lang.AFn"} (.getClassName %))
                      (.getStackTrace e))))

(defn pst
  "Prints to `*err*` the class, message and `ex-data` of the Throwable `e`,
  up to `depth` (default 12) of its frames, then each cause after
  `Caused by:`. Without an exception it prints nothing, since there is no
  `*e`. Returns nil."
  ([] nil)
  ([e-or-depth]
   (when (instance? Throwable e-or-depth)
     (pst e-or-depth 12)))
  ([e depth]
   (binding [*out* *err*]
     (when (compiler-phases (:clojure.error/phase (ex-data e)))
       (println "Note: The following stack trace applies to the reader or compiler, your code was not executed."))
     (println (exception-line e))
     (doseq [el (frames e depth)]
       (println (str \tab (stack-element-str el))))
     (when-let [cause (.getCause e)]
       (println "Caused by:")
       (pst cause (min depth (+ 2 (- (count (.getStackTrace cause))
                                     (count (.getStackTrace e))))))))))

(defn dir-fn
  "A sorted seq of the symbols naming the public Vars of the namespace `ns`, a
  symbol naming a namespace or an alias of `*ns*`."
  [ns]
  (sort (map first (ns-publics (the-ns (get (ns-aliases *ns*) ns ns))))))

(defmacro dir
  "Prints the [[dir-fn]] symbols of the namespace `nsname`, one per line."
  [nsname]
  `(doseq [v# (dir-fn '~nsname)]
     (println v#)))

(defn- print-doc
  "Prints the documentation block of the Var metadata `m`."
  [{n :ns nm :name :keys [arglists doc macro]}]
  (println "-------------------------")
  (println (str (when n (str (ns-name n) "/")) nm))
  (when arglists (prn arglists))
  (when macro (println "Macro"))
  (when doc (println " " doc)))

(defmacro doc
  "Prints the documentation of the Var named by `name` from its metadata:
  name, arglists, `Macro` for a macro and the docstring. The name is resolved
  when the expansion runs; one that resolves to no Var prints nothing."
  [name]
  `(when-let [v# (resolve '~name)]
     (#'clojure.repl/print-doc (meta v#))))
