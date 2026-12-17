(let [b (StringBuilder. "a😀éb")
      alias b]
  (prn (identical? b (.deleteCharAt b 3)) (str alias))
  (.deleteCharAt b 2)
  (prn (mapv int (str b)))
  (prn (.setLength b 1) (str alias))
  (.setLength b 24)
  (prn (.length b) (.capacity b) (int (nth (str b) 23)))
  (.setLength b 0)
  (prn (str b) (.capacity b)))
(let [b (StringBuilder. "a😀b")]
  (.deleteCharAt b 1)
  (prn (mapv int (str b))))
(let [b (StringBuilder. "a😀b")]
  (.setLength b 2)
  (prn (mapv int (str b))))
(let [b (StringBuilder. "ab")]
  (prn (try (.deleteCharAt b 2) (catch StringIndexOutOfBoundsException _ :delete)))
  (prn (try (.setLength b -1) (catch StringIndexOutOfBoundsException _ :resize)))
  (prn (str b)))
