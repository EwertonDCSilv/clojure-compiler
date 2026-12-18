(ns official-reader.instants-class)

(println (= java.util.Date (class #inst "2010-11-12T13:14:15.666")))
