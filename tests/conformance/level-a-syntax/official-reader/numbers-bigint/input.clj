(ns official-reader.numbers-bigint)

(println (instance? clojure.lang.BigInt 9223372036854775808))
(println (instance? clojure.lang.BigInt -9223372036854775809))
(println (instance? clojure.lang.BigInt 10000000000000000000000000000000000000000000000000))
(println (instance? clojure.lang.BigInt -10000000000000000000000000000000000000000000000000))
