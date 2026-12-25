;; `Compiler/specials` and `.setMacro`, as tools.macro reads the special
;; forms and potemkin and state-flow turn a function into a macro (#1269).
;; The Var's `:macro` key is not read: compiled Vars carry no metadata (#920).
(ns app.walker)

(def special-forms (into #{} (keys clojure.lang.Compiler/specials)))

(defmacro kinds [& forms]
  (list 'quote (mapv (fn [form] (if (contains? special-forms (first form)) :special :call))
                     forms)))

(defn twice [&form &env x]
  (list 'do x x))

(.setMacro #'twice)

(def n (atom 0))
(twice (swap! n inc))

(prn (count special-forms) (contains? special-forms 'if) (contains? special-forms 'let*)
     (contains? special-forms 'let) (contains? special-forms '&)
     (contains? special-forms 'clojure.core/import*) (map? clojure.lang.Compiler/specials)
     @n (kinds (if 1 2) (let [] 1) (fn* [] 1) (inc 1)))
