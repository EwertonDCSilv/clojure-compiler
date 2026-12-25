;; clojure.repl: demunge, root-cause, dir and pst without stack frames (#1219).
(ns user
  (:require [clojure.repl :as repl]
            [clojure.string :as str]))

(defn alpha "First." [x] x)
(defn beta "Second." [x] x)
(defn- hidden [x] x)

(defn pst-lines
  "The `pst` output of `e` without its tab-indented frame lines."
  [& args]
  (remove #(str/starts-with? % "\t")
          (str/split-lines (with-out-str (binding [*err* *out*] (apply repl/pst args))))))

(prn (repl/demunge "clojure.core$map") (repl/demunge "user$alpha_QMARK_"))
(prn (.getMessage (repl/root-cause (ex-info "a" {} (RuntimeException. "b")))))
(prn (repl/stack-element-str (StackTraceElement. "user$beta" "invoke" "user.clj" 2)))
(prn (repl/dir-fn 'user) (= (repl/dir-fn 'str) (repl/dir-fn 'clojure.string)))
(repl/dir user)
(prn (pst-lines (ex-info "outer" {:k 1} (IllegalStateException. "inner"))))
(prn (pst-lines (RuntimeException. "plain") 3))
(prn (pst-lines (ex-info "compile" {:clojure.error/phase :compilation})))
(prn (hidden 1))
