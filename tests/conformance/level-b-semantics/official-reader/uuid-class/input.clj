(ns official-reader.uuid-class)

(println (= java.util.UUID (class #uuid "550e8400-e29b-41d4-a716-446655440000")))
(println (.equals #uuid "550e8400-e29b-41d4-a716-446655440000"
                  #uuid "550e8400-e29b-41d4-a716-446655440000"))
(println (= (print-str #uuid "550e8400-e29b-41d4-a716-446655440000")
            "#uuid \"550e8400-e29b-41d4-a716-446655440000\""))
