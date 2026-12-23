<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Workflow;

use React\Promise\PromiseInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\Type;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Interceptor\HeaderInterface;
use Temporal\Interceptor\WorkflowOutboundCalls\ExecuteNexusOperationInput;
use Temporal\Interceptor\WorkflowOutboundCallsInterceptor;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Promise\WorkflowPromise;
use Temporal\Internal\Transport\Request\ExecuteNexusOperation;
use Temporal\Internal\Transport\Request\GetNexusOperationStarted;
use Temporal\Internal\Workflow\Process\Awaiter;
use Temporal\Nexus\Internal\Headers;
use Temporal\Worker\Transport\Command\RequestInterface;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationHandle;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\NexusServiceStubInterface;

class NexusOperationStub implements NexusServiceStubInterface
{
    /**
     * @param MarshallerInterface<array> $marshaller
     * @param Pipeline<WorkflowOutboundCallsInterceptor, PromiseInterface> $callsInterceptor
     */
    public function __construct(
        private readonly MarshallerInterface $marshaller,
        private readonly NexusOperationOptions $options,
        private readonly HeaderInterface $header,
        private readonly Pipeline $callsInterceptor,
    ) {}

    public function getOptions(): NexusOperationOptions
    {
        return $this->options;
    }

    public function execute(
        string $operation,
        array $args = [],
        Type|string|\ReflectionClass|\ReflectionType|null $returnType = null,
        array $nexusHeaders = [],
    ): mixed {
        Awaiter::assertManaged();

        return Awaiter::await($this->executeAsync($operation, $args, $returnType, $nexusHeaders));
    }

    public function executeAsync(
        string $operation,
        array $args = [],
        Type|string|\ReflectionClass|\ReflectionType|null $returnType = null,
        array $nexusHeaders = [],
    ): PromiseInterface {
        return WorkflowPromise::of(
            WorkflowPromise::unwrap($this->startAsync($operation, $args, $returnType, $nexusHeaders))
                ->then(
                    static fn(NexusOperationHandle $handle): PromiseInterface => WorkflowPromise::unwrap(
                        $handle->getResultAsync(),
                    ),
                ),
        );
    }

    public function start(
        string $operation,
        array $args = [],
        Type|string|\ReflectionClass|\ReflectionType|null $returnType = null,
        array $nexusHeaders = [],
    ): NexusOperationHandle {
        Awaiter::assertManaged();

        return Awaiter::await($this->startAsync($operation, $args, $returnType, $nexusHeaders));
    }

    public function startAsync(
        string $operation,
        array $args = [],
        Type|string|\ReflectionClass|\ReflectionType|null $returnType = null,
        array $nexusHeaders = [],
    ): PromiseInterface {
        return WorkflowPromise::of($this->callsInterceptor->with(
            fn(ExecuteNexusOperationInput $input): PromiseInterface => $this->startOperation($input),
            'executeNexusOperation',
        )(new ExecuteNexusOperationInput(
            $this->options->endpoint,
            $this->options->service,
            $operation,
            $args,
            $this->options,
            $returnType,
            $nexusHeaders,
        )));
    }

    protected function request(RequestInterface $request, bool $cancellable = true): PromiseInterface
    {
        return Workflow::getCurrentContext()->request($request, $cancellable);
    }

    private function startOperation(ExecuteNexusOperationInput $input): PromiseInterface
    {
        $options = $input->effectiveOptions();
        $endpoint = $options->endpoint;
        $service = $options->service;
        $operation = $input->operation;
        $this->assertOperationParams($endpoint, $service, $operation);
        $this->assertSingleInput($input->args);

        $startRequest = new ExecuteNexusOperation(
            endpoint: $endpoint,
            service: $service,
            operation: $operation,
            args: EncodedValues::fromValues($input->args),
            options: $this->marshaller->marshal($options),
            header: $this->header,
            nexusHeaders: Headers::normalize($input->nexusHeaders),
        );

        $startId = $startRequest->getID();

        $cancellable = $options->cancellationType !== NexusOperationCancellationType::Abandon;

        $operationToken = '';
        $resultPromise = $this->normalizeFailure(
            $this->request($startRequest, cancellable: $cancellable),
            $endpoint,
            $service,
            $operation,
            $operationToken,
        );
        $startedPromise = $this->normalizeFailure(
            $this->request(new GetNexusOperationStarted($startId)),
            $endpoint,
            $service,
            $operation,
            $operationToken,
        );

        return $this->handleFromStarted($startedPromise, $resultPromise, $input->returnType, $operationToken);
    }

    private function handleFromStarted(
        PromiseInterface $startedPromise,
        PromiseInterface $resultPromise,
        Type|string|\ReflectionClass|\ReflectionType|null $returnType,
        string &$operationToken,
    ): PromiseInterface {
        return $startedPromise->then(
            static function (ValuesInterface $values) use (
                &$operationToken,
                $resultPromise,
                $returnType
            ): NexusOperationHandle {
                $envelope = $values->getValue(0, NexusStartEnvelope::class);
                if ($envelope->async) {
                    $operationToken = $envelope->token;
                }

                return new NexusOperationHandle(
                    operationToken: $envelope->async ? $envelope->token : null,
                    rawResult: $resultPromise,
                    returnType: $returnType,
                );
            },
            static function (\Throwable $e) use ($resultPromise): never {
                // Start failed: the handle is never built, so consume the result promise
                // to keep its rejection from being left unhandled.
                $resultPromise->then(null, static fn(): null => null);
                throw $e;
            },
        );
    }

    private function assertSingleInput(array $args): void
    {
        if (\count($args) > 1) {
            throw new \InvalidArgumentException(\sprintf(
                'A Nexus operation accepts at most one input, %d given.',
                \count($args),
            ));
        }
    }

    private function assertOperationParams(string $endpoint, string $service, string $operation): void
    {
        if ($endpoint === '') {
            throw new \InvalidArgumentException(\sprintf(
                "Nexus stub for %s has no endpoint set. Call NexusOperationOptions::withEndpoint('your-endpoint') before passing options to newNexusServiceStub() or newUntypedNexusServiceStub().",
                $service !== '' ? "service '{$service}'" : 'this operation',
            ));
        }
        if ($service === '') {
            throw new \InvalidArgumentException(
                'Nexus service is empty; call NexusOperationOptions::withService() or pass a #[Service]-annotated interface to newNexusServiceStub()',
            );
        }
        if ($operation === '') {
            throw new \InvalidArgumentException('Nexus operation name must be a non-empty string');
        }
    }

    private function normalizeFailure(
        PromiseInterface $promise,
        string $endpoint,
        string $service,
        string $operation,
        string &$operationToken,
    ): PromiseInterface {
        return $promise->then(
            null,
            static function (\Throwable $e) use ($endpoint, $service, $operation, &$operationToken): never {
                if ($e instanceof NexusOperationFailure) {
                    throw $e;
                }
                $message = $e instanceof CanceledFailure
                    ? 'nexus operation cancelled'
                    : 'nexus operation completed unsuccessfully';
                throw new NexusOperationFailure(
                    message: $message,
                    scheduledEventId: 0,
                    endpoint: $endpoint,
                    service: $service,
                    operation: $operation,
                    operationToken: $operationToken,
                    previous: $e,
                );
            },
        );
    }
}
