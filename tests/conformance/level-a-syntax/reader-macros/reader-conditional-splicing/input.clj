[#?@(:clj [1 2]) 3]
{#?@(:cljn [:a 1] :clj [:b 2])}
(list #?@(:cljs [] :clj (:x :y)))
#?(:cljs #my.R{:a 1} :clj #{#?@(:clj [1 2])})
[#?@(:cljs [0] :default [])]
