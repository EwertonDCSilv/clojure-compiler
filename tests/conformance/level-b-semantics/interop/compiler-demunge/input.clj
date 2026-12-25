;; Compiler/demunge, the inverse of munge, as clojure.spec.alpha reads a
;; function's namespace and name from its class name (#1310).
(prn (clojure.lang.Compiler/demunge "clojure.core$assoc_in")
     (clojure.lang.Compiler/demunge "my_ns.core$valid_QMARK_")
     (clojure.lang.Compiler/demunge "a_GT__GT_b")
     (clojure.lang.Compiler/demunge "plain")
     (clojure.lang.Compiler/demunge "x__y")
     (clojure.lang.Compiler/demunge "_STAR_out_STAR_"))
(prn (symbol (clojure.lang.Compiler/demunge "my_app.core")
             (clojure.lang.Compiler/demunge "do_it_BANG_")))
