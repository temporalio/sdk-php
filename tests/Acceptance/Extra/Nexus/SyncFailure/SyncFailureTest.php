<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\SyncFailure;

use Carbon\CarbonInterval;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Nexus\Exception\ErrorType;
use Temporal\Nexus\Exception\HandlerException;
use Temporal\Nexus\Exception\OperationException;
use Temporal\Nexus\Exception\RetryBehavior;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusEndpoints;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusWorkerOptions;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(options: [NexusWorkerOptions::class, 'default'])]
class SyncFailureTest extends TestCase
{
    #[Test]
    public function operationExceptionsReachCallerAsApplicationAndCanceledFailures(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        self::assertSame(
            [
                'failWithCause' => [
                    [ApplicationFailure::class, 'OperationError', 'outer-business-error', null],
                    [ApplicationFailure::class, 'CustomBusinessType', 'CustomBusinessType: inner-business-message', 'detail-payload-marker'],
                ],
                'cancelAlways' => [[CanceledFailure::class]],
            ],
            $this->callOperations($state, $client, $endpoints, 'SyncFailureAppService', ['failWithCause', 'cancelAlways']),
        );
    }

    #[Test]
    public function handlerErrorsReachCallerAsHandlerExceptions(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        self::assertSame(
            [
                'badRequest' => [[HandlerException::class, 'BAD_REQUEST', false]],
                'internal' => [[HandlerException::class, 'INTERNAL', false]],
                'notFound' => [[HandlerException::class, 'NOT_FOUND', false]],
                'unauthorized' => [[HandlerException::class, 'UNAUTHORIZED', false]],
                'notRegistered' => [[HandlerException::class, 'NOT_FOUND', false]],
            ],
            $this->callOperations(
                $state,
                $client,
                $endpoints,
                'SyncHandlerErrorService',
                ['badRequest', 'internal', 'notFound', 'unauthorized', 'notRegistered'],
            ),
        );
    }

    private function callOperations(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
        string $service,
        array $operations,
    ): array {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'nexus-sync-failure');

        $stub = $client->newUntypedWorkflowStub(
            'Extra_Nexus_SyncFailure_Caller',
            WorkflowOptions::new()
                ->withTaskQueue(__NAMESPACE__)
                ->withWorkflowExecutionTimeout(CarbonInterval::seconds(30)),
        );
        $client->start($stub, $endpoint->name, $service, $operations);

        return $stub->getResult('array');
    }
}

#[Service(name: 'SyncFailureAppService')]
interface SyncFailureAppService
{
    #[Operation]
    public function failWithCause(string $input): string;

    #[Operation]
    public function cancelAlways(string $input): string;
}

#[ServiceHandler(SyncFailureAppService::class)]
class SyncFailureAppServiceHandler
{
    public function failWithCause(string $input): string
    {
        throw OperationException::failed(
            'outer-business-error',
            new ApplicationFailure(
                'inner-business-message',
                'CustomBusinessType',
                false,
                EncodedValues::fromValues(['detail-payload-marker']),
            ),
        );
    }

    public function cancelAlways(string $input): string
    {
        throw OperationException::canceled('operation canceled by the handler');
    }
}

#[Service(name: 'SyncHandlerErrorService')]
interface SyncHandlerErrorService
{
    #[Operation]
    public function badRequest(string $input): string;

    #[Operation]
    public function internal(string $input): string;

    #[Operation]
    public function notFound(string $input): string;

    #[Operation]
    public function unauthorized(string $input): string;
}

#[ServiceHandler(SyncHandlerErrorService::class)]
final class SyncHandlerErrorServiceImpl implements SyncHandlerErrorService
{
    public function badRequest(string $input): string
    {
        throw HandlerException::create(ErrorType::BadRequest, 'bad-request-msg');
    }

    public function internal(string $input): string
    {
        throw HandlerException::create(ErrorType::Internal, 'internal-msg', null, RetryBehavior::NonRetryable);
    }

    public function notFound(string $input): string
    {
        throw HandlerException::create(ErrorType::NotFound, 'not-found-msg');
    }

    public function unauthorized(string $input): string
    {
        throw HandlerException::create(ErrorType::Unauthorized, 'unauthorized-msg');
    }
}

#[WorkflowInterface]
class SyncFailureCallerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_SyncFailure_Caller')]
    public function run(string $endpoint, string $service, array $operations)
    {
        $stub = Workflow::newUntypedNexusOperationStub(
            NexusOperationOptions::new()
                ->withEndpoint($endpoint)
                ->withService($service)
                ->withScheduleToCloseTimeout(CarbonInterval::seconds(10)),
        );

        $results = [];
        foreach ($operations as $operation) {
            try {
                yield $stub->execute($operation, ['ignored']);
                $results[$operation] = 'no-exception';
            } catch (NexusOperationFailure $e) {
                $results[$operation] = self::describeCauses($e->getPrevious());
            }
        }

        return $results;
    }

    /**
     * @return list<list<string|null>>
     */
    private static function describeCauses(?\Throwable $cause): array
    {
        $chain = [];
        while ($cause instanceof ApplicationFailure) {
            $details = $cause->getDetails();
            $chain[] = [
                $cause::class,
                $cause->getType(),
                $cause->getOriginalMessage(),
                $details->count() === 0 ? null : $details->getValue(0, 'string'),
            ];
            $cause = $cause->getPrevious();
        }

        if ($cause instanceof HandlerException) {
            $chain[] = [$cause::class, $cause->rawErrorType, $cause->isRetryable()];
        } elseif ($cause !== null) {
            $chain[] = [$cause::class];
        }

        return $chain;
    }
}
