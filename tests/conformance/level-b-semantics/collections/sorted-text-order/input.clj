;; Order of text under sort and the sorted collections, and compare's magnitude
;; beyond strings (#1243): UTF-16 units, names by namespace then name, chars.
(prn (sort ["b" "a" "é" "e" "ab" ""]) (sort ["\uFFFF" "😀" "z"]))
(prn (sorted-set :b :a/b :a.c/b :a/a :c) (sort ['n/a 'a 'b 'm/z]))
(prn (sort [\c \a \b]) (sorted-map "b" 1 "a" 2 "😀" 3 "\uFFFF" 4))
(prn (compare "😀" "\uFFFF") (compare ["a"] ["c"]) (compare [:a 1] [:a 3]) (compare 'a/b 'a/b))
(prn (sort-by name [:x/b :a :c]) (sort compare ["bb" "b" "a"]) (sort #(compare %2 %1) ["a" "c" "b"]))
