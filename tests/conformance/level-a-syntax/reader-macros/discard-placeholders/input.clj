(println (#(+ 10 #_ %) 5))
(println (#(vector % #_ %3) 1 2 3))
(println (apply #(list #_ %&) [1 2 3]))
(println (#(do #_ #_ %2 [%1 %&] :ok) 1 2 3))
