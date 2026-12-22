(ns official-reader.explicit-line-column)

(println (= {:line 42 :column 99}
            (-> '^{:line 42 :column 99} (1 2) meta (select-keys [:line :column]))))
