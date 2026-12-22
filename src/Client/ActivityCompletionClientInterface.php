<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Client;

use Temporal\DataConverter\ActivitySerializationContext;
use Temporal\Exception\Client\ActivityCanceledException;
use Temporal\Exception\Client\ActivityPausedException;
use Temporal\Exception\Client\ActivityResetException;

/**
 * Used to complete asynchronously activities that called {@link
 * ActivityContext->doNotCompleteOnReturn()}.
 *
 * <p>Use {@link WorkflowClient->newActivityCompletionClient()} to create an instance.
 */
interface ActivityCompletionClientInterface
{
    public function withContext(ActivitySerializationContext $context): self;

    /**
     * @param mixed $result
     */
    public function complete(string $workflowId, ?string $runId, string $activityId, $result = null): void;

    /**
     * @param mixed $result
     */
    public function completeByToken(string $taskToken, $result = null): void;

    public function completeExceptionally(
        string $workflowId,
        ?string $runId,
        string $activityId,
        \Throwable $error,
    ): void;

    public function completeExceptionallyByToken(string $taskToken, \Throwable $error): void;

    public function reportCancellation(
        string $workflowId,
        ?string $runId,
        string $activityId,
        $details = null,
    ): void;

    public function reportCancellationByToken(string $taskToken, $details = null): void;

    /**
     * @param mixed $details
     *
     * @throws ActivityCanceledException
     * @throws ActivityPausedException
     * @throws ActivityResetException
     */
    public function recordHeartbeat(
        string $workflowId,
        ?string $runId,
        string $activityId,
        $details = null,
    );

    /**
     * @param mixed $details
     *
     * @throws ActivityCanceledException
     * @throws ActivityPausedException
     * @throws ActivityResetException
     */
    public function recordHeartbeatByToken(string $taskToken, $details = null);
}
