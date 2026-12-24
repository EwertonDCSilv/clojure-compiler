;; An unqualified special form in operator position is always the special
;; form, even when the namespace defines a macro of the same name; the macro
;; is reached qualified (#927). clojure.spec.alpha and schema rely on it.
(ns special-forms.shadowed
  (:refer-clojure :exclude [def]))

(def ^:dynamic *before* 1)

(defmacro def
  "A spec-style def: its own name is reached as special-forms.shadowed/def."
  [k v]
  [:macro k v])

(defmacro if
  "Counts its operands; the special form if still runs unqualified."
  [& xs]
  [:macro-if (count xs)])

(defmacro do
  "Counts its operands; the special form do still runs unqualified."
  [& xs]
  [:macro-do (count xs)])

(def ^:private after 3)

(println *before* after (special-forms.shadowed/def :k 1))
(println (if true :a :b) (special-forms.shadowed/if 1 2))
(println (do true :a :b) (special-forms.shadowed/do 1 2 3))
(println (let [x (if false 1 2)] (do :first x)))
