;; disj, format, partition-by and tree-seq evaluated while a macro expands
;; (#1221).
(defmacro disj-at-expansion []
  [(disj #{1 2 3} 2) (disj #{1 2} 3) (disj #{:a :b :c} :a :c) (disj nil 1)])

(defmacro format-at-expansion []
  [(format "%s-%d" "a" 3)
   (format "%5d|%-5d|%05d" 42 42 42)
   (format "%.2f %e" 3.14159 1234.5)
   (format "%x %X %o %c %b %%" 255 255 8 \z true)
   (format "%s %s" nil [1 2])])

(defmacro partition-by-at-expansion []
  [(mapv vec (partition-by odd? [1 1 2 4 3]))
   (mapv vec (partition-by identity "aabcc"))
   (vec (partition-by odd? []))])

(defmacro tree-seq-at-expansion []
  [(vec (tree-seq vector? seq [1 [2 [3]] 4]))
   (vec (tree-seq map? (comp seq :kids) {:id 1 :kids [{:id 2} {:id 3 :kids [{:id 4}]}]}))
   (count (tree-seq sequential? seq '()))])

(prn (disj-at-expansion))
(prn (format-at-expansion))
(prn (partition-by-at-expansion))
(prn (tree-seq-at-expansion))
