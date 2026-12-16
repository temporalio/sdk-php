<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Activity;

use Temporal\Activity\ActivityCancellationDetails;
use Temporal\Activity\ActivityContextInterface;
use Temporal\Activity\ActivityInfo;
use Temporal\DataConverter\ActivitySerializationContext;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\Type;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\Client\ActivityCanceledException;
use Temporal\Exception\Client\ActivityCompletionException;
use Temporal\Exception\Client\ActivityPausedException;
use Temporal\Exception\Client\ActivityResetException;
use Temporal\Exception\Client\ServiceClientException;
use Temporal\Interceptor\ActivityOutbound\GetInfoInput;
use Temporal\Interceptor\ActivityOutboundCallsInterceptor;
use Temporal\Interceptor\HeaderInterface;
use Temporal\Internal\Interceptor\HeaderCarrier;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Internal\Marshaller\Meta\Marshal;
use Temporal\Worker\Transport\RPCConnectionInterface;

final class ActivityContext implements ActivityContextInterface, HeaderCarrier
{
    #[Marshal(name: 'info')]
    private ActivityInfo $info;

    private bool $doNotCompleteOnReturn = false;
    private ?\WeakReference $instance = null;
    private ?ActivityCancellationDetails $cancellationDetails = null;
    private ?ActivitySerializationContext $serializationContext = null;

    /**
     * @param Pipeline<ActivityOutboundCallsInterceptor, ActivityInfo> $callsInterceptor
     */
    public function __construct(
        private readonly RPCConnectionInterface $rpc,
        private DataConverterInterface $converter,
        private ValuesInterface $input,
        private HeaderInterface $header,
        private readonly Pipeline $callsInterceptor,
        private ?ValuesInterface $lastHeartbeatDetails = null,
    ) {
        $this->info = new ActivityInfo();
    }

    public function getInfo(): ActivityInfo
    {
        return $this->callsInterceptor->with(
            fn(): ActivityInfo => clone $this->info,
            /** @see ActivityOutboundCallsInterceptor::getInfo() */
            'getInfo',
        )(new GetInfoInput());
    }

    public function getOriginalInfo(): ActivityInfo
    {
        return $this->info;
    }

    public function getInput(): ValuesInterface
    {
        return $this->input;
    }

    public function getHeader(): HeaderInterface
    {
        return $this->header;
    }

    public function withInput(ValuesInterface $input): self
    {
        $context = clone $this;
        $context->input = $input;

        return $context;
    }

    public function withHeader(HeaderInterface $header): self
    {
        $context = clone $this;
        $context->header = $header;

        return $context;
    }

    public function withLastHeartbeatDetails(?ValuesInterface $lastHeartbeatDetails): self
    {
        $context = clone $this;
        $context->lastHeartbeatDetails = $lastHeartbeatDetails;

        return $context;
    }

    public function withSerializationContext(?ActivitySerializationContext $context): self
    {
        $clone = clone $this;
        $clone->serializationContext = $context;
        $clone->input = $this->input->withSerializationContext($context);
        $clone->lastHeartbeatDetails = $this->lastHeartbeatDetails?->withSerializationContext($context);

        return $clone;
    }

    public function applySerializationContext(ValuesInterface $values): void
    {
        $values->setDataConverter($this->converter);
        $values->setSerializationContext($this->serializationContext);
    }

    public function getDataConverter(): DataConverterInterface
    {
        return $this->converter;
    }

    public function hasHeartbeatDetails(): bool
    {
        return $this->lastHeartbeatDetails !== null;
    }

    /**
     * @param Type|string $type
     */
    public function getLastHeartbeatDetails($type = null): mixed
    {
        if (!$this->hasHeartbeatDetails()) {
            return null;
        }

        return $this->lastHeartbeatDetails->getValue(0, $type);
    }

    public function doNotCompleteOnReturn(): void
    {
        $this->doNotCompleteOnReturn = true;
    }

    public function isDoNotCompleteOnReturn(): bool
    {
        return $this->doNotCompleteOnReturn;
    }

    public function heartbeat(mixed $details): void
    {
        // we use native host process RPC here to avoid excessive GRPC connections and to handle throttling
        // on Golang end

        $heartbeat = EncodedValues::fromValues([$details], $this->converter);
        $heartbeat->setSerializationContext($this->serializationContext);
        $details = $heartbeat->toPayloads()->serializeToString();

        try {
            $response = $this->rpc->call(
                'temporal.RecordActivityHeartbeat',
                [
                    'taskToken' => \base64_encode($this->info->taskToken),
                    'details' => \base64_encode($details),
                ],
            );

            $cancelled = (bool) ($response['canceled'] ?? false);
            $paused = (bool) ($response['paused'] ?? false);
            $reset = (bool) ($response['reset'] ?? false);

            if ($cancelled || $paused || $reset) {
                $this->cancellationDetails ??= new ActivityCancellationDetails(
                    cancelRequested: $cancelled,
                    paused: $paused,
                    reset: $reset,
                );

                throw match (true) {
                    $cancelled => ActivityCanceledException::fromActivityInfo($this->info),
                    $paused => ActivityPausedException::fromActivityInfo($this->info),
                    $reset => ActivityResetException::fromActivityInfo($this->info),
                };
            }
        } catch (ServiceClientException $e) {
            throw ActivityCompletionException::fromActivityInfo($this->info, $e);
        }
    }

    public function getCancellationDetails(): ?ActivityCancellationDetails
    {
        return $this->cancellationDetails;
    }

    public function getInstance(): object
    {
        \assert($this->instance !== null, 'Activity instance is not available');
        $activity = $this->instance->get();
        \assert($activity !== null, 'Activity instance is not available');
        return $activity;
    }

    /**
     * Set activity instance.
     *
     * @param object $instance Activity instance.
     * @return $this
     * @internal
     */
    public function withInstance(object $instance): self
    {
        $clone = clone $this;
        $clone->instance = \WeakReference::create($instance);
        return $clone;
    }
}
