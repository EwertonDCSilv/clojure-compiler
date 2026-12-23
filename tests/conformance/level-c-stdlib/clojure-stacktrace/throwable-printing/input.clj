;; clojure.stacktrace: root causes, throwable headers and trace elements (#1219).
(ns user
  (:require [clojure.stacktrace :as st]
            [clojure.string :as str]))

(def inner (RuntimeException. "inner"))
(def outer (ex-info "outer" {:k 1} inner))

(defn headers
  "The lines of `text` that are not stack frames."
  [text]
  (remove #(str/starts-with? % " ") (str/split-lines text)))

(prn (.getMessage (st/root-cause outer)) (identical? inner (st/root-cause inner)))
(st/print-throwable outer)
(newline)
(st/print-throwable inner)
(newline)
(st/print-trace-element (StackTraceElement. "user$f__12" "invoke" "user.clj" 3))
(newline)
(st/print-trace-element (StackTraceElement. "java.lang.String" "valueOf" "String.java" 10))
(newline)
(st/print-trace-element (StackTraceElement. "user$f" "invokeStatic" nil -1))
(newline)
(prn (headers (with-out-str (st/print-stack-trace outer))))
(prn (headers (with-out-str (st/print-cause-trace outer 3))))
