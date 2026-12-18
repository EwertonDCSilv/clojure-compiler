(ns control-flow.case-star-error)

(prn (let [g 1] (case* g 0 0 :d {1 [1 :a]} :compact :weird)))
