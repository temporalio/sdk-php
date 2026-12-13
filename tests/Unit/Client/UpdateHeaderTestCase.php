<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client;

use Temporal\Api\Common\V1\Payload;
use Temporal\Api\Update\V1\UpdateRef;
use Temporal\Api\Workflowservice\V1\ExecuteMultiOperationRequest;
use Temporal\Api\Workflowservice\V1\ExecuteMultiOperationResponse;
use Temporal\Api\Workflowservice\V1\ExecuteMultiOperationResponse\Response;
use Temporal\Api\Workflowservice\V1\StartWorkflowExecutionResponse;
use Temporal\Api\Workflowservice\V1\UpdateWorkflowExecutionRequest;
use Temporal\Api\Workflowservice\V1\UpdateWorkflowExecutionResponse;
use Temporal\Client\GRPC\Context;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\WorkflowClient;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\Interceptor\Header;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Interceptor\WorkflowClient\UpdateInput;
use Temporal\Interceptor\WorkflowClient\UpdateWithStartInput;
use Temporal\Interceptor\WorkflowClientCallsInterceptor;
use Temporal\Tests\Unit\AbstractUnit;

final class UpdateHeaderTestCase extends AbstractUnit
{
    /**
     * @return iterable<string, array{bool, bool}>
     */
    public static function headers(): iterable
    {
        yield 'update, client converter' => [false, false];
        yield 'update with start, client converter' => [true, false];
        yield 'update, explicit converter' => [false, true];
        yield 'update with start, explicit converter' => [true, true];
    }

    #[\Testo\Data\DataProvider('headers')]
    #[\Testo\Test]
    public function testHeaderConversion(bool $withStart, bool $explicitConverter): void
    {
        $converter = \JMac\Testing\Double::for(DataConverterInterface::class);
        $headerConverter = $explicitConverter ? \JMac\Testing\Double::for(DataConverterInterface::class) : $converter;
        $encoded = new Payload(['metadata' => ['encoding' => 'custom/header'], 'data' => 'converted']);
        $raw = new Payload(['metadata' => ['encoding' => 'custom/raw'], 'data' => "\x00raw\xff"]);
        $rawBytes = $raw->serializeToString();

        $headerConverter->expects('toPayload')->times(1)->with('value', \JMac\Testing\Matching\Argument::remaining())->returns($encoded);
        $headerConverter->expects('fromPayload')->never();
        if ($explicitConverter) {
            $converter->expects('toPayload')->never();
            $converter->expects('fromPayload')->never();
        }
        $header = $explicitConverter
            ? Header::fromPayloadCollection(['raw' => $raw], $headerConverter)->withValue('value', 'value')
            : Header::fromValues(['value' => 'value'])->withValue('raw', $raw);

        $interceptor = \JMac\Testing\Double::for(WorkflowClientCallsInterceptor::class);
        $interceptor->allows('update')->resolves(static fn(UpdateInput $input, callable $next) => $next($input->with(header: $header)));
        $interceptor->allows('updateWithStart')->resolves(static fn(UpdateWithStartInput $input, callable $next) => $next(
            $input->with(updateInput: $input->updateInput->with(header: $header)),
        ));

        $service = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $service->allows('getContext')->returns(Context::default());
        $service->allows('withContext')->returns($service);
        $response = (new UpdateWorkflowExecutionResponse())->setUpdateRef(
            (new UpdateRef())->setUpdateId('update-id'),
        );
        $checkHeader = static function (UpdateWorkflowExecutionRequest $request) use ($encoded, $rawBytes): void {
            $fields = $request->getRequest()->getInput()->getHeader()->getFields();
            \Testo\Assert::count($fields, 2);
            \Testo\Assert::same($fields['value']->serializeToString(), $encoded->serializeToString());
            \Testo\Assert::same($fields['raw']->serializeToString(), $rawBytes);
        };
        if ($withStart) {
            $service->expects('ExecuteMultiOperation')->times(1)->resolves(static function (ExecuteMultiOperationRequest $request) use ($checkHeader, $response) {
                $checkHeader($request->getOperations()[1]->getUpdateWorkflow());

                return (new ExecuteMultiOperationResponse())->setResponses([
                    (new Response())->setStartWorkflow(
                        (new StartWorkflowExecutionResponse())->setRunId('run-id'),
                    ),
                    (new Response())->setUpdateWorkflow($response),
                ]);
            });
        } else {
            $service->expects('UpdateWorkflowExecution')->times(1)->resolves(static function (UpdateWorkflowExecutionRequest $request) use ($checkHeader, $response) {
                $checkHeader($request);

                return $response;
            });
        }
        $client = new WorkflowClient(
            $service,
            converter: $converter,
            interceptorProvider: new SimplePipelineProvider([$interceptor]),
        );

        if ($withStart) {
            $client->updateWithStart($client->newUntypedWorkflowStub('workflow'), 'update');
        } else {
            $client->newUntypedRunningWorkflowStub('workflow-id')->startUpdate('update');
        }

        \Testo\Assert::same($header->getDataConverter(), $headerConverter);
        \Testo\Assert::same($raw->serializeToString(), $rawBytes);
    }
}
