import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type ChangeEvent,
  type CompositionEvent,
  type KeyboardEvent,
} from "react";

export interface UseImeSafeInputOptions {
  value: string;
  onValueChange: (value: string) => void;
  onDebouncedChange: (value: string) => void;
  onCommit: () => void;
  onCancel: () => void;
  livePreviewEnabled: boolean;
  debounceMs?: number;
}

export interface UseImeSafeInputResult {
  isComposing: boolean;
  handleChange: (e: ChangeEvent<HTMLTextAreaElement>) => void;
  handleCompositionStart: () => void;
  handleCompositionEnd: (e: CompositionEvent<HTMLTextAreaElement>) => void;
  handleKeyDown: (e: KeyboardEvent<HTMLTextAreaElement>) => void;
  cancelPendingDebounce: () => void;
  scheduleDebounced: (nextValue: string, enabledOverride?: boolean, delayOverrideMs?: number) => void;
}

export function useImeSafeInput({
  value,
  onValueChange,
  onDebouncedChange,
  onCommit,
  onCancel,
  livePreviewEnabled,
  debounceMs = 500,
}: UseImeSafeInputOptions): UseImeSafeInputResult {
  const [isComposing, setIsComposing] = useState(false);
  const isComposingRef = useRef(false);
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const latestValueRef = useRef(value);
  latestValueRef.current = value;

  const onValueChangeRef = useRef(onValueChange);
  onValueChangeRef.current = onValueChange;

  const onDebouncedChangeRef = useRef(onDebouncedChange);
  onDebouncedChangeRef.current = onDebouncedChange;

  const onCommitRef = useRef(onCommit);
  onCommitRef.current = onCommit;

  const onCancelRef = useRef(onCancel);
  onCancelRef.current = onCancel;

  const livePreviewEnabledRef = useRef(livePreviewEnabled);
  livePreviewEnabledRef.current = livePreviewEnabled;

  const debounceMsRef = useRef(debounceMs);
  debounceMsRef.current = debounceMs;

  const cancelPendingDebounce = useCallback(() => {
    if (timerRef.current !== null) {
      clearTimeout(timerRef.current);
      timerRef.current = null;
    }
  }, []);

  const scheduleDebounced = useCallback(
    (nextValue: string, enabledOverride?: boolean, delayOverrideMs?: number) => {
      cancelPendingDebounce();
      const enabled = enabledOverride ?? livePreviewEnabledRef.current;
      if (!enabled) {
        return;
      }
      const delay = delayOverrideMs ?? debounceMsRef.current;
      timerRef.current = setTimeout(() => {
        timerRef.current = null;
        if (!isComposingRef.current) {
          onDebouncedChangeRef.current(nextValue);
        }
      }, delay);
    },
    [cancelPendingDebounce]
  );

  useEffect(() => {
    if (!livePreviewEnabled) {
      cancelPendingDebounce();
    }
  }, [livePreviewEnabled, cancelPendingDebounce]);

  useEffect(() => {
    return () => {
      cancelPendingDebounce();
    };
  }, [cancelPendingDebounce]);

  const handleCompositionStart = useCallback(() => {
    isComposingRef.current = true;
    setIsComposing(true);
    cancelPendingDebounce();
  }, [cancelPendingDebounce]);

  const handleCompositionEnd = useCallback(
    (e: CompositionEvent<HTMLTextAreaElement>) => {
      isComposingRef.current = false;
      setIsComposing(false);
      const composedValue = e.currentTarget.value;
      if (composedValue !== latestValueRef.current) {
        onValueChangeRef.current(composedValue);
      }
      scheduleDebounced(composedValue);
    },
    [scheduleDebounced]
  );

  const handleChange = useCallback(
    (e: ChangeEvent<HTMLTextAreaElement>) => {
      const nextValue = e.target.value;
      onValueChangeRef.current(nextValue);

      const nativeEvent = e.nativeEvent as InputEvent | undefined;
      const nativeComposing =
        isComposingRef.current || Boolean(nativeEvent?.isComposing);
      if (nativeComposing) {
        cancelPendingDebounce();
        return;
      }

      scheduleDebounced(nextValue);
    },
    [cancelPendingDebounce, scheduleDebounced]
  );

  const handleKeyDown = useCallback(
    (e: KeyboardEvent<HTMLTextAreaElement>) => {
      const nativeComposing =
        isComposingRef.current ||
        Boolean(e.nativeEvent?.isComposing) ||
        e.keyCode === 229;

      if (nativeComposing) {
        return;
      }

      if (e.key === "Enter" && !e.shiftKey) {
        e.preventDefault();
        cancelPendingDebounce();
        onCommitRef.current();
        return;
      }

      if (e.key === "Escape") {
        e.preventDefault();
        cancelPendingDebounce();
        onCancelRef.current();
      }
    },
    [cancelPendingDebounce]
  );

  return {
    isComposing,
    handleChange,
    handleCompositionStart,
    handleCompositionEnd,
    handleKeyDown,
    cancelPendingDebounce,
    scheduleDebounced,
  };
}
