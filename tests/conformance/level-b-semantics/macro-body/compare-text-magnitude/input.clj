(prn (compare "a" "c") (compare "abc" "ab") (compare "ab" "abcd") (compare "é" "e") (compare "" "xyz"))
(prn (compare :a :c) (compare :x/a :z/a) (compare 'b 'a) (compare 'n/a 'a) (compare \a \c) (compare \z \a))
