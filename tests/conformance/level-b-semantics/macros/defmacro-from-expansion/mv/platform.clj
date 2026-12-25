(ns mv.platform)

(defmacro deftime
  "Its body at macro-definition time on the JVM, as macrovich's deftime."
  [& body]
  (when (not (:ns &env)) `(do ~@body)))
