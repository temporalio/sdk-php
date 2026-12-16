<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Client;

use Temporal\Api\Workflowservice\V1 as Proto;
use Temporal\Client\ActivityCompletionClientInterface;
use Temporal\Client\ClientOptions;
use Temporal\Client\GRPC\BaseClient;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\GRPC\StatusCode;
use Temporal\DataConverter\ActivitySerializationContext;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ExternalStorage\StorageDriverActivityInfo;
use Temporal\DataConverter\ExternalStorage\StorageDriverWorkflowInfo;
use Temporal\Exception\Client\ActivityCanceledException;
use Temporal\Exception\Client\ActivityCompletionFailureException;
use Temporal\Exception\Client\ActivityNotExistsException;
use Temporal\Exception\Client\ActivityPausedException;
use Temporal\Exception\Client\ActivityResetException;
use Temporal\Exception\Client\ServiceClientException;
use Temporal\Exception\Failure\FailureConverter;

final class ActivityCompletionClient implements ActivityCompletionClientInterface
{
    private ServiceClientInterface $client;
    private ClientOptions $clientOptions;
    private DataConverterInterface $converter;
    private ?ActivitySerializationContext $context = null;

    public function __construct(
        ServiceClientInterface $client,
        ClientOptions $clientOptions,
        DataConverterInterface $converter,
    ) {
        $this->client = $client;
        $this->clientOptions = $clientOptions;
        $this->converter = $converter;
    }

    public function withContext(ActivitySerializationContext $context): self
    {
        $clone = clone $this;
        $clone->context = $context;

        return $clone;
    }

    public function complete(string $workflowId, ?string $runId, string $activityId, $result = null): void
    {
        $r = new Proto\RespondActivityTaskCompletedByIdRequest();
        $r
            ->setIdentity($this->clientOptions->identity)
            ->setNamespace($this->clientOptions->namespace)
            ->setWorkflowId($workflowId)
            ->setRunId($runId ?? '')
            ->setActivityId($activityId);

        $input = $this->encode(\array_slice(\func_get_args(), 3));
        if (!$input->isEmpty()) {
            $r->setResult($input->toPayloads());
        }

        try {
            $this->targetedClient($workflowId, $runId, $activityId)->RespondActivityTaskCompletedById($r);
        } catch (ServiceClientException $e) {
            if ($e->getCode() === StatusCode::NOT_FOUND) {
                throw ActivityNotExistsException::fromPreviousWithActivityId($activityId, $e);
            }

            throw ActivityCompletionFailureException::fromPreviousWithActivityId($activityId, $e);
        }
    }

    public function completeByToken(string $taskToken, $result = null): void
    {
        $r = new Proto\RespondActivityTaskCompletedRequest();

        $r
            ->setIdentity($this->clientOptions->identity)
            ->setNamespace($this->clientOptions->namespace)
            ->setTaskToken($taskToken);

        $input = $this->encode(\array_slice(\func_get_args(), 1));
        if (!$input->isEmpty()) {
            $r->setResult($input->toPayloads());
        }

        try {
            $this->targetedClient()->RespondActivityTaskCompleted($r);
        } catch (ServiceClientException $e) {
            if ($e->getCode() === StatusCode::NOT_FOUND) {
                throw ActivityNotExistsException::fromPrevious($e);
            }

            throw ActivityCompletionFailureException::fromPrevious($e);
        }
    }

    public function completeExceptionally(
        string $workflowId,
        ?string $runId,
        string $activityId,
        \Throwable $error,
    ): void {
        $r = new Proto\RespondActivityTaskFailedByIdRequest();
        $r
            ->setIdentity($this->clientOptions->identity)
            ->setNamespace($this->clientOptions->namespace)
            ->setWorkflowId($workflowId)
            ->setRunId($runId ?? '')
            ->setActivityId($activityId);

        $r->setFailure(FailureConverter::mapExceptionToFailure($error, $this->converter, $this->context));

        try {
            $this->targetedClient($workflowId, $runId, $activityId)->RespondActivityTaskFailedById($r);
        } catch (ServiceClientException $e) {
            if ($e->getCode() === StatusCode::NOT_FOUND) {
                throw ActivityNotExistsException::fromPreviousWithActivityId($activityId, $e);
            }

            throw ActivityCompletionFailureException::fromPreviousWithActivityId($activityId, $e);
        }
    }

    public function completeExceptionallyByToken(string $taskToken, \Throwable $error): void
    {
        $r = new Proto\RespondActivityTaskFailedRequest();
        $r
            ->setIdentity($this->clientOptions->identity)
            ->setNamespace($this->clientOptions->namespace)
            ->setTaskToken($taskToken);

        $r->setFailure(FailureConverter::mapExceptionToFailure($error, $this->converter, $this->context));

        try {
            $this->targetedClient()->RespondActivityTaskFailed($r);
        } catch (ServiceClientException $e) {
            if ($e->getCode() === StatusCode::NOT_FOUND) {
                throw ActivityNotExistsException::fromPrevious($e);
            }

            throw ActivityCompletionFailureException::fromPrevious($e);
        }
    }

    public function reportCancellation(string $workflowId, ?string $runId, string $activityId, $details = null): void
    {
        $r = new Proto\RespondActivityTaskCanceledByIdRequest();
        $r
            ->setIdentity($this->clientOptions->identity)
            ->setNamespace($this->clientOptions->namespace)
            ->setWorkflowId($workflowId)
            ->setRunId($runId ?? '')
            ->setActivityId($activityId);

        if (\func_num_args() == 4) {
            $input = $this->encode([$details]);
            $r->setDetails($input->toPayloads());
        }

        try {
            $this->targetedClient($workflowId, $runId, $activityId)->RespondActivityTaskCanceledById($r);
        } catch (ServiceClientException $e) {
            // There is nothing that can be done at this point so let's just ignore.
        }
    }

    public function reportCancellationByToken(string $taskToken, $details = null): void
    {
        $r = new Proto\RespondActivityTaskCanceledRequest();
        $r
            ->setIdentity($this->clientOptions->identity)
            ->setNamespace($this->clientOptions->namespace)
            ->setTaskToken($taskToken);

        if (\func_num_args() == 2) {
            $input = $this->encode([$details]);
            $r->setDetails($input->toPayloads());
        }

        try {
            $this->targetedClient()->RespondActivityTaskCanceled($r);
        } catch (ServiceClientException $e) {
            // There is nothing that can be done at this point so let's just ignore.
        }
    }

    public function recordHeartbeat(string $workflowId, ?string $runId, string $activityId, $details = null): void
    {
        $r = new Proto\RecordActivityTaskHeartbeatByIdRequest();
        $r
            ->setIdentity($this->clientOptions->identity)
            ->setNamespace($this->clientOptions->namespace)
            ->setWorkflowId($workflowId)
            ->setRunId($runId ?? '')
            ->setActivityId($activityId);

        if (\func_num_args() == 4) {
            $input = $this->encode([$details]);
            $r->setDetails($input->toPayloads());
        }

        try {
            $response = $this->targetedClient($workflowId, $runId, $activityId)->RecordActivityTaskHeartbeatById($r);
            $this->checkHeartbeatResponse($response);
        } catch (ServiceClientException $e) {
            if ($e->getCode() === StatusCode::NOT_FOUND) {
                throw ActivityNotExistsException::fromPreviousWithActivityId($activityId, $e);
            }

            throw ActivityCompletionFailureException::fromPreviousWithActivityId($activityId, $e);
        }
    }

    public function recordHeartbeatByToken(string $taskToken, $details = null): void
    {
        $r = new Proto\RecordActivityTaskHeartbeatRequest();
        $r
            ->setIdentity($this->clientOptions->identity)
            ->setNamespace($this->clientOptions->namespace)
            ->setTaskToken($taskToken);

        if (\func_num_args() == 2) {
            $input = $this->encode([$details]);
            $r->setDetails($input->toPayloads());
        }

        try {
            $response = $this->targetedClient()->RecordActivityTaskHeartbeat($r);
            $this->checkHeartbeatResponse($response);
        } catch (ServiceClientException $e) {
            if ($e->getCode() === StatusCode::NOT_FOUND) {
                throw ActivityNotExistsException::fromPrevious($e);
            }

            throw ActivityCompletionFailureException::fromPrevious($e);
        }
    }

    /**
     * Throw an exception if the server reports that the activity is canceled, paused or reset.
     *
     * The order of the checks is the same as in {@see \Temporal\Internal\Activity\ActivityContext::heartbeat()}.
     *
     * @throws ActivityCanceledException
     * @throws ActivityPausedException
     * @throws ActivityResetException
     */
    private function checkHeartbeatResponse(
        Proto\RecordActivityTaskHeartbeatResponse|Proto\RecordActivityTaskHeartbeatByIdResponse $response,
    ): void {
        $canceled = $response->getCancelRequested();
        $paused = $response->getActivityPaused();
        $reset = $response->getActivityReset();

        if (!$canceled && !$paused && !$reset) {
            return;
        }

        throw match (true) {
            $canceled => new ActivityCanceledException(),
            $paused => new ActivityPausedException(),
            default => new ActivityResetException(),
        };
    }

    private function encode(array $values): EncodedValues
    {
        return EncodedValues::fromValues($values, $this->converter)->withSerializationContext($this->context);
    }

    private function targetedClient(?string $workflowId = null, ?string $runId = null, ?string $activityId = null): ServiceClientInterface
    {
        if ($this->context === null || !$this->client instanceof BaseClient) {
            return $this->client;
        }

        if ($workflowId === null || $workflowId === '') {
            $workflowId = $this->context->workflowId;
        }

        if ($workflowId !== null && $workflowId !== '') {
            return $this->client->withStorageTarget(new StorageDriverWorkflowInfo(
                namespace: $this->context->namespace,
                workflowId: $workflowId,
                runId: $runId ?? '',
                workflowType: $this->context->workflowType ?? '',
            ));
        }

        return $this->client->withStorageTarget(new StorageDriverActivityInfo(
            namespace: $this->context->namespace,
            activityId: $activityId ?? '',
            runId: $runId ?? '',
            activityType: $this->context->activityType,
        ));
    }
}
