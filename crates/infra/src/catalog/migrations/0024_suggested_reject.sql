-- Why a photo is suggested for rejection (#312): 'blurred' or 'duplicate'
-- (core::ranking::RejectReason), NULL for none. Derived like `keeper`:
-- rewritten with the scores, never a decision.

ALTER TABLE photo_score ADD COLUMN reject_reason TEXT;
