(ns official-reader.metadata)

(println (= (meta '^:static ^:awesome ^{:static false :bar :baz} sym)
            {:awesome true, :bar :baz, :static true}))
