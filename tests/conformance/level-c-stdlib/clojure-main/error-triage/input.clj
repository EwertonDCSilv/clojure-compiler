;; clojure.main: demunging, error triage and REPL messages (#1219).
(ns user
  (:require [clojure.main :as main]
            [clojure.string :as str]))

(prn (map main/demunge ["clojure.core$map" "user$f_QMARK_" "my_ns.core$a_DASH_b$fn__123"
                        "foo$_PLUS_" "x_y" "user$_STAR_x_STAR_" "a$_LT__EQ_"]))
(prn (main/stack-element-str (StackTraceElement. "user$f_BANG_" "invoke" "user.clj" 7))
     (main/stack-element-str (StackTraceElement. "java.lang.String" "valueOf" "String.java" 3)))
(prn (.getMessage (main/root-cause (ex-info "a" {} (ex-info "b" {})))))
(def execution {:via [{:type 'clojure.lang.ExceptionInfo :message "boom" :data {:a 1}}]
                :trace [['clojure.core$map "invokeStatic" "core.clj" 10]
                        ['my_app.core$run_BANG_ 'invoke "core.clj" 42]]
                :cause "boom"})
(prn (main/ex-triage execution))
(print (main/ex-str (main/ex-triage execution)))
(prn (main/ex-triage {:via [{:type 'java.lang.RuntimeException :message "x"}] :trace []}))
(print (main/ex-str (main/ex-triage {:via [{:type 'java.lang.RuntimeException :message "x"}] :trace []})))
(def compile-error {:phase :compile-syntax-check
                    :via [{:type 'clojure.lang.Compiler$CompilerException
                           :data {:clojure.error/source "NO_SOURCE_PATH" :clojure.error/line 3
                                  :clojure.error/column 5 :clojure.error/symbol 'let}}
                          {:type 'java.lang.IllegalArgumentException :message "bad binding"}]})
(prn (main/ex-triage compile-error))
(print (main/ex-str (main/ex-triage compile-error)))
(def read-error {:phase :read-source
                 :via [{:type 'clojure.lang.Compiler$CompilerException
                        :data {:clojure.error/source "src/a.clj" :clojure.error/line 2}}
                       {:type 'java.lang.RuntimeException :message "EOF while reading"
                        :data {:clojure.error/line 2 :clojure.error/column 9}}]})
(prn (main/ex-triage read-error))
(print (main/ex-str (main/ex-triage read-error)))
(doseq [phase [:macroexpansion :compilation :macro-syntax-check]]
  (print (main/ex-str {:clojure.error/phase phase :clojure.error/symbol 'm
                       :clojure.error/class 'java.lang.ArithmeticException
                       :clojure.error/cause "oops" :clojure.error/line 4})))
(print (main/ex-str {:clojure.error/phase :print-eval-result :clojure.error/symbol 'pr
                     :clojure.error/class 'java.lang.Exception :clojure.error/cause "p"}))
(let [lines (str/split-lines (main/err->msg (ex-info "boom" {})))]
  (prn (str/starts-with? (first lines) "Execution error (ExceptionInfo) at ") (second lines)))
