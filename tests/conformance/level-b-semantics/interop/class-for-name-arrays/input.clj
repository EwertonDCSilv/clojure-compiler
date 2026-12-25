(ns b.class-for-name-arrays)

;; Array classes are found by their binary names (#1355).
(println (= (class (long-array 1)) (Class/forName "[J")) (= (class (byte-array 1)) (Class/forName "[B")) (= (class (object-array 1)) (Class/forName "[Ljava.lang.Object;")))
(println (Class/forName "java.lang.String") (= String (Class/forName "java.lang.String")))
(println (some? (Class/forName "[D")) (some? (Class/forName "[F")) (some? (Class/forName "[I")) (some? (Class/forName "[Z")))
(println (try (Class/forName "no.such.Klass") (catch ClassNotFoundException e (.getMessage e))))
