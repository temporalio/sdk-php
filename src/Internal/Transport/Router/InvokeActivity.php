<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Transport\Router;

use React\Promise\Deferred;
use Temporal\Activity;
use Temporal\Activity\ActivityInfo;
use Temporal\DataConverter\ActivitySerializationContext;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Client\ActivityCanceledException;
use Temporal\Exception\DoNotCompleteOnResultException;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Interceptor\ActivityInbound\ActivityInput;
use Temporal\Interceptor\ActivityInboundInterceptor;
use Temporal\Interceptor\PipelineProvider;
use Temporal\Internal\Activity\ActivityContext;
use Temporal\Internal\Declaration\Prototype\ActivityPrototype;
use Temporal\Internal\ServiceContainer;
use Temporal\Worker\Transport\Command\ServerRequestInterface;
use Temporal\Worker\Transport\RPCConnectionInterface;

class InvokeActivity extends Route
{
    /**
     * @var string
     */
    private const ERROR_NOT_FOUND = 'Activity with the specified name "%s" was not registered';

    private ServiceContainer $services;
    private RPCConnectionInterface $rpc;
    private PipelineProvider $interceptorProvider;

    public function __construct(
        ServiceContainer $services,
        RPCConnectionInterface $rpc,
        PipelineProvider $interceptorProvider,
    ) {
        $this->rpc = $rpc;
        $this->services = $services;
        $this->interceptorProvider = $interceptorProvider;
    }

    public function handle(ServerRequestInterface $request, array $headers, Deferred $resolver): void
    {
        $options = $request->getOptions();
        $payloads = $request->getPayloads();
        $header = $request->getHeader();
        $heartbeatDetails = null;

        // always in binary format
        $taskToken = $options['info']['TaskToken'] ?? '';
        $options['info']['TaskToken'] = \base64_decode($taskToken);

        if (($options['heartbeatDetails'] ?? 0) !== 0) {
            $offset = \count($payloads) - ($options['heartbeatDetails'] ?? 0);

            $heartbeatDetails = EncodedValues::sliceValues($this->services->dataConverter, $payloads, $offset);
            $payloads = EncodedValues::sliceValues($this->services->dataConverter, $payloads, 0, $offset);
        }

        $context = new ActivityContext(
            $this->rpc,
            $this->services->dataConverter,
            $payloads,
            $header,
            $heartbeatDetails,
        );
        /** @var ActivityContext $context */
        $context = $this->services->marshaller->unmarshal($options, $context);

        $info = $context->getInfo();
        $serializationContext = ActivitySerializationContext::fromActivityInfo($info, $this->isLocal());
        $context = $context->withSerializationContext($serializationContext);

        $prototype = $this->findDeclarationOrFail($context->getInfo());

        try {
            // Create ActivityInstance
            $instance = $prototype->getInstance();

            // Register Activity instance in the context
            $context = $context->withInstance($instance->getContext());
            $handler = $instance->getHandler();

            // Define Context for interceptors Pipeline
            Activity::setCurrentContext($context);

            // Run Activity in an interceptors pipeline
            $result = $this->interceptorProvider
                ->getPipeline(ActivityInboundInterceptor::class)
                ->with(
                    static function (ActivityInput $input) use ($handler, $context): mixed {
                        Activity::setCurrentContext(
                            $context->withInput($input->arguments)->withHeader($input->header),
                        );
                        return $handler($input->arguments);
                    },
                    /** @see ActivityInboundInterceptor::handleActivityInbound() */
                    'handleActivityInbound',
                )(new ActivityInput($context->getInput(), $context->getHeader()));

            /** @var ActivityContext $context */
            $context = Activity::getCurrentContext();
            if ($context->isDoNotCompleteOnReturn()) {
                $resolver->reject(DoNotCompleteOnResultException::create());
            } else {
                $resultPayloads = EncodedValues::fromValues([$result]);
                $context->applySerializationContext($resultPayloads);
                $resolver->resolve($resultPayloads);
            }
        } catch (\Throwable $e) {
            TemporalFailure::bindSerializationContext($e, $serializationContext);

            $resolver->reject(self::toActivityFailure($e, $context));
        } finally {
            $finalizer = $this->services->activities->getFinalizer();
            if ($finalizer !== null) {
                \call_user_func($finalizer, $e ?? null);
            }
            Activity::setCurrentContext(null);
        }
    }

    protected function isLocal(): bool
    {
        return false;
    }

    /**
     * An activity may be reported as canceled only if the server has requested its cancellation.
     * Any other cancellation error is a regular activity failure that is subject to the activity
     * retry policy.
     */
    private static function toActivityFailure(\Throwable $e, ActivityContext $context): \Throwable
    {
        if ($context->isCancelRequested()
            || (!$e instanceof CanceledFailure && !$e instanceof ActivityCanceledException)
        ) {
            return $e;
        }

        return new ApplicationFailure($e->getMessage(), $e::class, false, previous: $e);
    }

    private function findDeclarationOrFail(ActivityInfo $info): ActivityPrototype
    {
        $activity = $this->services->activities->find($info->type->name);

        if ($activity === null) {
            throw new \LogicException(\sprintf(self::ERROR_NOT_FOUND, $info->type->name));
        }

        return $activity;
    }
}
