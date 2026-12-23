(ns interop.character-class)

;; class and type of a character are java.lang.Character, which dispatches by
;; class with Object as its ancestor (#1094).

(prn (class \a) (type \a) (class (char 955)) (= Character (class \a)))
(prn (instance? Character \a) (instance? Object \a) (instance? Character "a")
     (instance? Comparable \a) (let [c Character] (instance? c \b)))
(defmulti describe class)
(defmethod describe Character [c] [:char c])
(defmethod describe Object [x] [:object x])
(prn (describe \z) (describe 1) (describe "s"))
(defmulti fallback class)
(defmethod fallback Object [x] [:object x])
(prn (fallback \q))
(prn (try (/ 2 \a) (catch ClassCastException e (.getMessage e))))
(prn (mapv class [\a 1 "a" :k]))
