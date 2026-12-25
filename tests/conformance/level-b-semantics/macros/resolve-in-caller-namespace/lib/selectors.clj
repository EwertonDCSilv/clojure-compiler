(ns lib.selectors)

;; A helper that classifies a catch selector as slingshot's gen-catch does:
;; resolve runs in the namespace that expands the macro, *ns* (#1259).
(defn selector-kind [s]
  (let [r (resolve s)]
    (cond (class? r) :class
          (var? r) :var
          :else :other)))
