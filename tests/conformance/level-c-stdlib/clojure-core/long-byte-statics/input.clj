(ns long-byte-statics)

(def samples [0 1 -1 7 255 Long/MIN_VALUE Long/MAX_VALUE 0x5555555555555555])

;; Long/bitCount: the number of one bits in the 64-bit two's complement.
(prn (mapv #(Long/bitCount %) samples))

;; Long/numberOfLeadingZeros: 64 for zero, 0 for every negative value.
(prn (mapv #(Long/numberOfLeadingZeros %) samples))

;; Long/numberOfTrailingZeros: 64 for zero.
(prn (mapv #(Long/numberOfTrailingZeros %) samples))

;; Long/reverse: the bits in the opposite order.
(prn (mapv #(Long/reverse %) samples))
(prn (= samples (mapv #(Long/reverse (Long/reverse %)) samples)))

;; (Long. x) of an integer or decimal text.
(prn (Long. 5) (Long. -1) (Long. "42") (Long. "-9223372036854775808"))
(prn (try (Long. "4x") (catch NumberFormatException e (ex-message e))))

;; Byte/MIN_VALUE and Byte/MAX_VALUE are Bytes.
(prn Byte/MIN_VALUE Byte/MAX_VALUE)
(prn (instance? Byte Byte/MIN_VALUE) (instance? Byte Byte/MAX_VALUE))
(prn (+ Byte/MAX_VALUE 1) (- Byte/MIN_VALUE 1))
