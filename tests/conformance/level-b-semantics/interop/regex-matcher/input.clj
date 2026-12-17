(ns regex-matcher)

(let [pattern (re-pattern "([a-z]+)([0-9]+)?")
      a (.matcher pattern "abc12")
      b (.matcher pattern "z")
      c (.matcher pattern "1abc")]
  (prn (try (.group a) (catch IllegalStateException _ :no-match)))
  (prn (.matches a) (.group a) (.group a 1) (.group a 2))
  (prn (.matches b) (.group b 1) (.group b 2) (.group a))
  (prn (.matches c) (try (.group c 0) (catch IllegalStateException _ :no-match)))
  (prn (try (.group a -1) (catch IndexOutOfBoundsException _ :index))
       (try (.group a 3) (catch IndexOutOfBoundsException _ :index)))
  (prn (.matches a) (.group a 0)))
