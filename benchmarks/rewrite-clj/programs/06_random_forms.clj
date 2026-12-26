(ns random-forms
  "Generates pseudo-random Clojure source from a seed, then parses, walks and
  edits every form with rewrite-clj.

  Usage: `06_random_forms.clj SEED COUNT [MAX-DEPTH] [BUDGET]`. MAX-DEPTH
  (default 4) bounds the nesting and BUDGET (default 200) the number of
  compound forms per generated form. The generator in `rct.support` is
  deterministic, so the native binary and the JVM see the same forms."
  (:require [clojure.string :as str]
            [rewrite-clj.node :as n]
            [rewrite-clj.parser :as p]
            [rewrite-clj.zip :as z]
            [rct.support :as s]))

(def atoms
  "Leaf tokens, including the number, character and keyword syntaxes."
  ["0" "42" "-7" "0x1F" "1N" "3/4" "2.5" "1e3" "1.5M" "\\a" "\\newline" "\\u0041"
   "\"s\"" "\"a\\\"b\"" "\"\"" ":k" ":ns/k" "::auto" "sym" "ns/sym" "a.b" "->x" "*d*"
   "nil" "true" "false" "#\"r+\"" "##Inf" "%" "."])

(def separators
  "Whitespace and comma runs placed between elements."
  [" " " " "  " "\n" ", " "\n  " "\t"])

(def ^:private limits
  "Current `[max-depth remaining-budget]` of the generator."
  (atom [4 200]))

(declare gen-form)

(defn gen-elements
  "Up to five generated forms, joined by separators."
  [depth]
  (let [k (s/rand-below 5)]
    (str/join (for [_ (range k)] (str (gen-form depth) (s/pick separators))))))

(defn gen-pairs
  "An even number of generated forms, for map literals."
  [depth]
  (str/join " " (for [i (range (* 2 (s/rand-below 3)))] (str (gen-form depth) (when (odd? i) ",")))))

(defn gen-compound
  "A collection or reader-macro form whose children are one level deeper."
  [depth]
  (let [d (inc depth)]
    (case (s/rand-below 14)
      0 (str "(" (gen-elements d) ")")
      1 (str "[" (gen-elements d) "]")
      2 (str "{" (gen-pairs d) "}")
      3 (str "#{" (gen-elements d) "}")
      4 (str "'" (gen-form d))
      5 (str "`(" (gen-form d) " ~" (gen-form d) " ~@" (gen-form d) ")")
      6 (str "#(f % " (gen-form d) ")")
      7 (str "@" (gen-form d))
      8 (str "^:m " (gen-form d))
      9 (str "^{:t " (gen-form d) "} " (gen-form d))
      10 (str "#_ " (gen-form d) " " (gen-form d))
      11 (str "; c" (s/rand-below 9) "\n" (gen-form d))
      12 (str "#?(:clj " (gen-form d) " :cljs " (gen-form d) ")")
      13 (str "#:ns{:a " (gen-form d) "}"))))

(defn gen-form
  "A generated form: an atom, or a compound while the depth and budget allow."
  [depth]
  (let [[max-depth budget] @limits]
    (if (or (>= depth max-depth) (<= budget 0) (< (s/rand-below 10) 4))
      (s/pick atoms)
      (do (swap! limits update 1 dec)
          (gen-compound depth)))))

(defn random-edit
  "Moves a pseudo-random number of `z/next` steps and replaces that node."
  [text]
  (let [steps (s/rand-below 8)
        loc (nth (iterate z/next (z/of-string text)) steps)]
    (if (or (nil? loc) (z/end? loc))
      text
      (z/root-string (z/replace loc 'X)))))

(defn check
  "Prints the round trip, the tag counts, the s-expression and one edit of `text`."
  [i text]
  (let [node (p/parse-string-all text)]
    (println i (pr-str (s/clip 120 text)))
    (println "  roundtrip" (= text (n/string node)))
    (s/show "  tags" #(frequencies (map z/tag (take-while (complement z/end?) (iterate z/next (z/of-string text))))))
    (s/show "  sexprs" #(vec (n/sexprs (n/children node))))
    (s/show "  edit" #(random-edit text))))

(let [[seed-arg count-arg depth-arg budget-arg] *command-line-args*
      seed (parse-long (or seed-arg "1"))
      total (parse-long (or count-arg "100"))
      max-depth (parse-long (or depth-arg "4"))
      budget (parse-long (or budget-arg "200"))]
  (s/reseed! seed)
  (println "seed" seed "count" total "max-depth" max-depth "budget" budget)
  (doseq [i (range total)]
    (reset! limits [max-depth budget])
    (let [text (gen-form 0)]
      (s/attempt #(check i text)))))
