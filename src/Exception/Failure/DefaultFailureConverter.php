<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Exception\Failure;

use Temporal\Api\Common\V1\ActivityType;
use Temporal\Api\Common\V1\WorkflowExecution;
use Temporal\Api\Common\V1\WorkflowType;
use Temporal\Api\Failure\V1\ActivityFailureInfo;
use Temporal\Api\Failure\V1\ApplicationFailureInfo;
use Temporal\Api\Failure\V1\CanceledFailureInfo;
use Temporal\Api\Failure\V1\ChildWorkflowExecutionFailureInfo;
use Temporal\Api\Failure\V1\Failure;
use Temporal\Api\Failure\V1\ServerFailureInfo;
use Temporal\Api\Failure\V1\TerminatedFailureInfo;
use Temporal\Api\Failure\V1\TimeoutFailureInfo;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\SerializationContext;
use Temporal\DataConverter\SerializationContextAwareInterface;
use Temporal\DataConverter\Type;
use Temporal\Exception\Client\ActivityCanceledException;
use Temporal\Exception\DataConverterException;
use Temporal\Internal\Support\DateInterval;

final class DefaultFailureConverter implements FailureConverterInterface
{
    private const ENCODED_FAILURE_MESSAGE = 'Encoded failure';

    public function __construct(
        private readonly bool $encodeCommonAttributes = false,
    ) {}

    public function failureToException(
        Failure $failure,
        DataConverterInterface $converter,
        ?SerializationContext $context = null,
    ): TemporalFailure {
        [$message, $stackTrace] = $this->decodeCommonAttributes($failure, $converter, $context);

        $e = $this->createFailureException($failure, $message, $converter, $context);
        $e->setFailure($failure);

        if ($stackTrace !== '') {
            $e->setOriginalStackTrace($stackTrace);
        }

        if ($context !== null) {
            $e->setSerializationContext($context);
        }

        return $e;
    }

    public function exceptionToFailure(
        \Throwable $e,
        DataConverterInterface $converter,
        ?SerializationContext $context = null,
    ): Failure {
        $failure = new Failure();

        if ($e instanceof TemporalFailure) {
            if ($context !== null && $e->getSerializationContext() === null) {
                $e->setSerializationContext($context);
            }

            $e->setDataConverter($converter);

            if ($e->getFailure() !== null) {
                if (
                    $e->hasOriginalStackTrace()
                    && $e->getFailure()->getStackTrace() === ''
                    && !$e->getFailure()->hasEncodedAttributes()
                ) {
                    $e->getFailure()->setStackTrace($e->getOriginalStackTrace());
                }

                return $e->getFailure();
            }
        }

        $failure->setMessage(
            $e instanceof ApplicationFailure || $e instanceof TimeoutFailure
                ? $e->getOriginalMessage()
                : $e->getMessage(),
        );

        $failure->setSource('PHP_SDK')->setStackTrace(self::generateStackTraceString($e));

        if ($e->getPrevious() !== null) {
            $failure->setCause($this->exceptionToFailure($e->getPrevious(), $converter, $context));
        }

        switch (true) {
            case $e instanceof ApplicationFailure:
                $info = new ApplicationFailureInfo();
                $info->setType($e->getType());
                $info->setNonRetryable($e->isNonRetryable());
                $info->setCategory($e->getApplicationErrorCategory()->value);

                // Set Next Retry Delay
                $nextRetry = DateInterval::toDuration($e->getNextRetryDelay());
                $nextRetry === null or $info->setNextRetryDelay($nextRetry);

                if (!$e->getDetails()->isEmpty()) {
                    $info->setDetails($e->getDetails()->toPayloads());
                }

                $failure->setApplicationFailureInfo($info);
                break;

            case $e instanceof TimeoutFailure:
                $info = new TimeoutFailureInfo();

                if (!$e->getLastHeartbeatDetails()->isEmpty()) {
                    $info->setLastHeartbeatDetails($e->getLastHeartbeatDetails()->toPayloads());
                }

                $failure->setTimeoutFailureInfo($info);
                break;

            case $e instanceof CanceledFailure:
                $info = new CanceledFailureInfo();

                if (!$e->getDetails()->isEmpty()) {
                    $info->setDetails($e->getDetails()->toPayloads());
                }

                $failure->setCanceledFailureInfo($info);
                break;

            case $e instanceof TerminatedFailure:
                $failure->setTerminatedFailureInfo(new TerminatedFailureInfo());
                break;

            case $e instanceof ServerFailure:
                $failure->setServerFailureInfo(new ServerFailureInfo());
                break;

            case $e instanceof ActivityFailure:
                $info = new ActivityFailureInfo();
                $info
                    ->setActivityId($e->getActivityId())
                    ->setActivityType(new ActivityType([
                        'name' => $e->getActivityType(),
                    ]))
                    ->setIdentity($e->getIdentity())
                    ->setRetryState($e->getRetryState())
                    ->setScheduledEventId($e->getScheduledEventId())
                    ->setStartedEventId($e->getStartedEventId());

                $failure->setActivityFailureInfo($info);
                break;

            case $e instanceof ChildWorkflowFailure:
                $info = new ChildWorkflowExecutionFailureInfo();
                $info
                    ->setInitiatedEventId($e->getInitiatedEventId())
                    ->setStartedEventId($e->getStartedEventId())
                    ->setNamespace($e->getNamespace())
                    ->setRetryState($e->getRetryState())
                    ->setWorkflowType(new WorkflowType([
                        'name' => $e->getWorkflowType(),
                    ]))
                    ->setWorkflowExecution(new WorkflowExecution([
                        'workflow_id' => $e->getExecution()->getID(),
                        'run_id' => $e->getExecution()->getRunID(),
                    ]));

                $failure->setChildWorkflowExecutionFailureInfo($info);
                break;

            case $e instanceof ActivityCanceledException:
                $failure->setCanceledFailureInfo(new CanceledFailureInfo());
                break;

            default:
                $info = new ApplicationFailureInfo();
                $info->setType($e::class);
                $info->setNonRetryable(false);
                $failure->setApplicationFailureInfo($info);
        }

        if ($this->encodeCommonAttributes) {
            $this->encodeCommonAttributes($failure, $converter, $context);
        }

        return $failure;
    }

    private static function generateStackTraceString(\Throwable $e, bool $skipInternal = true): string
    {
        /** @var list<array{
         *     function?: non-empty-string|null,
         *     line?: int<0, max>|null,
         *     file?: non-empty-string|null,
         *     class?: class-string|null,
         *     object?: object|null,
         *     type?: string|null,
         *     args?: array|null
         * }> $frames
         */
        $frames = $e->getTrace();

        $numPad = \strlen((string) (\count($frames) - 1)) + 2;
        // Skipped frames
        $internals = [];
        $isFirst = true;
        $result = [];

        foreach ($frames as $i => $frame) {
            if (!\is_array($frame)) {
                continue;
            }

            $renderer = static fn(): string => \sprintf(
                "%s%s%s\n%s%s%s%s(%s)",
                \str_pad("#$i", $numPad, ' '),
                $frame['file'] ?? '[internal function]',
                isset($frame['line']) ? ":{$frame['line']}" : '',
                \str_repeat(' ', $numPad),
                $frame['class'] ?? '',
                $frame['type'] ?? '',
                $frame['function'] ?? '',
                self::renderTraceAttributes($frame['args'] ?? []),
            );

            if ($skipInternal && \str_starts_with($frame['class'] ?? '', 'Temporal\\')) {
                if (!$isFirst) {
                    $internals[] = $renderer;
                    $isFirst = false;
                    continue;
                }

                $skipInternal = false;
            }

            $isFirst = false;
            if (\count($internals) > 2) {
                $result[] = \sprintf(
                    '[%d hidden internal calls]',
                    \count($internals),
                );
            } else {
                $result = [...$result, ...\array_map(static fn(callable $renderer) => $renderer(), $internals)];
            }

            $internals = [];
            $result[] = $renderer();
        }

        if ($internals !== []) {
            $result[] = \sprintf('[%d hidden internal calls]', \count($internals));
        }

        return \implode("\n", $result);
    }

    private static function renderTraceAttributes(array $args): string
    {
        if ($args === []) {
            return '';
        }

        $result = [];
        foreach ($args as $arg) {
            $result[] = match (true) {
                $arg => 'true',
                $arg === false => 'false',
                $arg === null => 'null',
                \is_array($arg) => 'array(' . \count($arg) . ')',
                \is_object($arg) => \get_class($arg),
                \is_string($arg) => (string) \json_encode(
                    \strlen($arg) > 50
                        ? \substr($arg, 0, 50) . '...'
                        : $arg,
                    JSON_UNESCAPED_UNICODE | JSON_INVALID_UTF8_SUBSTITUTE,
                ),
                \is_scalar($arg) => (string) $arg,
                default => \get_debug_type($arg),
            };
        }

        return \implode(',', $result);
    }

    private static function withContext(
        DataConverterInterface $converter,
        ?SerializationContext $context,
    ): DataConverterInterface {
        return $context !== null && $converter instanceof SerializationContextAwareInterface
            ? $converter->withSerializationContext($context)
            : $converter;
    }

    private function encodeCommonAttributes(
        Failure $failure,
        DataConverterInterface $converter,
        ?SerializationContext $context,
    ): void {
        $attributes = self::withContext($converter, $context)->toPayload([
            'message' => $failure->getMessage(),
            'stack_trace' => $failure->getStackTrace(),
        ]);

        $failure
            ->setEncodedAttributes($attributes)
            ->setMessage(self::ENCODED_FAILURE_MESSAGE)
            ->setStackTrace('');
    }

    /**
     * @return array{string, string}
     */
    private function decodeCommonAttributes(
        Failure $failure,
        DataConverterInterface $converter,
        ?SerializationContext $context,
    ): array {
        $message = $failure->getMessage();
        $stackTrace = $failure->getStackTrace();
        $payload = $failure->getEncodedAttributes();
        if ($payload === null) {
            return [$message, $stackTrace];
        }

        try {
            $attributes = self::withContext($converter, $context)->fromPayload($payload, Type::TYPE_ARRAY);
        } catch (DataConverterException) {
            return [$message, $stackTrace];
        }

        if (\is_string($attributes['message'] ?? null)) {
            $message = $attributes['message'];
        }

        if (\is_string($attributes['stack_trace'] ?? null)) {
            $stackTrace = $attributes['stack_trace'];
        }

        return [$message, $stackTrace];
    }

    private function createFailureException(
        Failure $failure,
        string $message,
        DataConverterInterface $converter,
        ?SerializationContext $context,
    ): TemporalFailure {
        $previous = null;

        if ($failure->hasCause()) {
            $previous = $this->failureToException($failure->getCause(), $converter, $context);
        }

        switch (true) {
            case $failure->hasApplicationFailureInfo():
                $info = $failure->getApplicationFailureInfo();
                \assert($info instanceof ApplicationFailureInfo);

                $details = $info->hasDetails()
                    ? EncodedValues::fromPayloads($info->getDetails(), $converter)
                    : EncodedValues::empty();

                return new ApplicationFailure(
                    $message,
                    $info->getType(),
                    $info->getNonRetryable(),
                    $details,
                    $previous,
                    DateInterval::parseOrNull($info->getNextRetryDelay()),
                    ApplicationErrorCategory::tryFrom($info->getCategory()) ?? ApplicationErrorCategory::Unspecified,
                );

            case $failure->hasTimeoutFailureInfo():
                $info = $failure->getTimeoutFailureInfo();
                \assert($info instanceof TimeoutFailureInfo);

                $details = $info->hasLastHeartbeatDetails()
                    ? EncodedValues::fromPayloads($info->getLastHeartbeatDetails(), $converter)
                    : EncodedValues::empty()
                ;

                return new TimeoutFailure($message, $details, $info->getTimeoutType(), $previous);

            case $failure->hasCanceledFailureInfo():
                $info = $failure->getCanceledFailureInfo();
                \assert($info instanceof CanceledFailureInfo);

                $details = $info->hasDetails()
                    ? EncodedValues::fromPayloads($info->getDetails(), $converter)
                    : EncodedValues::empty()
                ;

                return new CanceledFailure($message, $details, $previous);

            case $failure->hasTerminatedFailureInfo():
                return new TerminatedFailure($message, $previous);

            case $failure->hasServerFailureInfo():
                $info = $failure->getServerFailureInfo();
                \assert($info instanceof ServerFailureInfo);
                return new ServerFailure($message, $info->getNonRetryable(), $previous);

            case $failure->hasResetWorkflowFailureInfo():
                $info = $failure->getResetWorkflowFailureInfo();
                $details = $info->hasLastHeartbeatDetails()
                    ? EncodedValues::fromPayloads($info->getLastHeartbeatDetails(), $converter)
                    : EncodedValues::empty();

                return new ApplicationFailure(
                    $message,
                    'ResetWorkflow',
                    false,
                    $details,
                    $previous,
                );

            case $failure->hasActivityFailureInfo():
                $info = $failure->getActivityFailureInfo();
                \assert($info instanceof ActivityFailureInfo);

                return new ActivityFailure(
                    $info->getScheduledEventId(),
                    $info->getStartedEventId(),
                    $info->getActivityType()->getName(),
                    $info->getActivityId(),
                    $info->getRetryState(),
                    $info->getIdentity(),
                    $previous,
                );

            case $failure->hasChildWorkflowExecutionFailureInfo():
                $info = $failure->getChildWorkflowExecutionFailureInfo();
                $execution = $info->getWorkflowExecution();
                \assert($execution instanceof WorkflowExecution);

                return new ChildWorkflowFailure(
                    $info->getInitiatedEventId(),
                    $info->getStartedEventId(),
                    $info->getWorkflowType()->getName(),
                    new \Temporal\Workflow\WorkflowExecution(
                        $execution->getWorkflowId(),
                        $execution->getRunId(),
                    ),
                    $info->getNamespace(),
                    $info->getRetryState(),
                    $previous,
                );

            default:
                throw new \InvalidArgumentException('Failure info not set');
        }
    }
}
