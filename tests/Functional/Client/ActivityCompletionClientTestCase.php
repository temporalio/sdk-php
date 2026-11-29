<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Functional\Client;

use Temporal\Api\Enums\V1\EventType;
use Temporal\Api\Workflow\V1\PendingActivityInfo;
use Temporal\Api\Workflowservice\V1\DescribeWorkflowExecutionRequest;
use Temporal\Client\GRPC\ServiceClient;
use Temporal\Client\WorkflowClient;
use Temporal\DataConverter\DataConverter;
use Temporal\Exception\Client\ActivityCompletionFailureException;
use Temporal\Exception\Client\ActivityNotExistsException;
use Temporal\Exception\Client\WorkflowFailedException;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\DefaultFailureConverter;
use Temporal\Testing\TemporalServer;
use Temporal\Tests\Activity\ExternalActivityFixturePaths;

/**
 * @group client
 * @group functional
 */
class ActivityCompletionClientTestCase extends AbstractClient
{
    public function testCompleteAsyncActivityById()
    {
        $client = $this->createClient();
        $simple = $client->newUntypedWorkflowStub('AsyncActivityWorkflow');

        $e = $client->start($simple, 'hello world');
        $this->assertNotEmpty($e->getExecution()->getID());
        $this->assertNotEmpty($e->getExecution()->getRunID());

        sleep(2);
        $this->assertFileExists(ExternalActivityFixturePaths::idPath());
        $data = json_decode(file_get_contents(ExternalActivityFixturePaths::idPath()));
        unlink(ExternalActivityFixturePaths::tokenPath());
        unlink(ExternalActivityFixturePaths::idPath());

        $act = $client->newActivityCompletionClient();

        $act->complete($data->id, null, $data->activityId, 'Completed Externally by ID');

        $this->assertSame('Completed Externally by ID', $simple->getResult(0));
    }

    public function testCompleteAsyncActivityByIdExplicit()
    {
        $client = $this->createClient();
        $simple = $client->newUntypedWorkflowStub('AsyncActivityWorkflow');

        $e = $client->start($simple, 'hello world');
        $this->assertNotEmpty($e->getExecution()->getID());
        $this->assertNotEmpty($e->getExecution()->getRunID());

        sleep(1);
        $this->assertFileExists(ExternalActivityFixturePaths::idPath());
        $data = json_decode(file_get_contents(ExternalActivityFixturePaths::idPath()));
        unlink(ExternalActivityFixturePaths::tokenPath());
        unlink(ExternalActivityFixturePaths::idPath());

        $act = $client->newActivityCompletionClient();

        $act->complete($data->id, $data->runId, $data->activityId, 'Completed Externally by ID explicit');

        $this->assertSame('Completed Externally by ID explicit', $simple->getResult(0));
    }

    public function testCompleteAsyncActivityByIdInvalid()
    {
        $client = $this->createClient();
        $simple = $client->newUntypedWorkflowStub('AsyncActivityWorkflow');

        $e = $client->start($simple, 'hello world');
        $this->assertNotEmpty($e->getExecution()->getID());
        $this->assertNotEmpty($e->getExecution()->getRunID());

        sleep(1);
        $this->assertFileExists(ExternalActivityFixturePaths::idPath());
        $data = json_decode(file_get_contents(ExternalActivityFixturePaths::idPath()));
        unlink(ExternalActivityFixturePaths::tokenPath());
        unlink(ExternalActivityFixturePaths::idPath());

        $act = $client->newActivityCompletionClient();

        try {
            $act->complete($data->id, null, "invalid activity id", 'Completed Externally by ID');
        } catch (\Throwable $e) {
            $this->assertInstanceOf(ActivityNotExistsException::class, $e);
        }

        $act->complete($data->id, $data->runId, $data->activityId, 'Completed Externally by ID explicit');
    }

    public function testCompleteAsyncActivityByToken()
    {
        $client = $this->createClient();
        $simple = $client->newUntypedWorkflowStub('AsyncActivityWorkflow');

        $e = $client->start($simple, 'hello world');
        $this->assertNotEmpty($e->getExecution()->getID());
        $this->assertNotEmpty($e->getExecution()->getRunID());

        sleep(1);
        $this->assertFileExists(ExternalActivityFixturePaths::tokenPath());
        $taskToken = file_get_contents(ExternalActivityFixturePaths::tokenPath());
        unlink(ExternalActivityFixturePaths::tokenPath());
        unlink(ExternalActivityFixturePaths::idPath());

        $act = $client->newActivityCompletionClient();

        $act->completeByToken($taskToken, 'Completed Externally');

        $this->assertSame('Completed Externally', $simple->getResult(0));
    }

    public function testCompleteAsyncActivityByTokenInvalid()
    {
        $client = $this->createClient();
        $simple = $client->newUntypedWorkflowStub('AsyncActivityWorkflow');

        $e = $client->start($simple, 'hello world');
        $this->assertNotEmpty($e->getExecution()->getID());
        $this->assertNotEmpty($e->getExecution()->getRunID());

        sleep(1);
        $this->assertFileExists(ExternalActivityFixturePaths::tokenPath());
        $taskToken = file_get_contents(ExternalActivityFixturePaths::tokenPath());

        unlink(ExternalActivityFixturePaths::tokenPath());
        unlink(ExternalActivityFixturePaths::idPath());

        $act = $client->newActivityCompletionClient();

        try {
            $act->completeByToken('broken' . $taskToken, 'Completed Externally');
        } catch (\Throwable $e) {
            $this->assertInstanceOf(ActivityCompletionFailureException::class, $e);
        }

        $act->completeByToken($taskToken, 'Completed Externally by broken token');
    }

    public function testCompleteAsyncActivityByTokenExceptionally()
    {
        $client = $this->createClient();
        $simple = $client->newUntypedWorkflowStub('AsyncActivityWorkflow');

        $e = $client->start($simple, 'hello world');
        $this->assertNotEmpty($e->getExecution()->getID());
        $this->assertNotEmpty($e->getExecution()->getRunID());

        sleep(1);
        $this->assertFileExists(ExternalActivityFixturePaths::tokenPath());
        $taskToken = file_get_contents(ExternalActivityFixturePaths::tokenPath());
        unlink(ExternalActivityFixturePaths::tokenPath());
        unlink(ExternalActivityFixturePaths::idPath());

        $act = $client->newActivityCompletionClient();

        $act->completeExceptionallyByToken($taskToken, new \Error('manually triggered'));
        try {
            $simple->getResult();
        } catch (WorkflowFailedException $e) {
            $this->assertInstanceOf(ActivityFailure::class, $e->getPrevious());
            $this->assertStringContainsString('AsyncActivityWorkflow', $e->getPrevious()->getMessage());

            $e = $e->getPrevious();

            $this->assertInstanceOf(ApplicationFailure::class, $e->getPrevious());
            $this->assertStringContainsString('manually triggered', $e->getPrevious()->getMessage());
        }
    }

    public function testCompleteAsyncActivityExceptionallyWithEncodedFailureAttributes()
    {
        $client = $this->createClient();
        $encodingClient = new WorkflowClient(
            ServiceClient::create(TemporalServer::address()),
            converter: DataConverter::createDefault()
                ->withFailureConverter(new DefaultFailureConverter(encodeCommonAttributes: true)),
        );
        $simple = $client->newUntypedWorkflowStub('AsyncActivityWorkflow');

        $run = $client->start($simple, 'hello world');

        sleep(1);
        $this->assertFileExists(ExternalActivityFixturePaths::tokenPath());
        $taskToken = file_get_contents(ExternalActivityFixturePaths::tokenPath());
        unlink(ExternalActivityFixturePaths::tokenPath());
        unlink(ExternalActivityFixturePaths::idPath());

        $encodingClient->newActivityCompletionClient()
            ->completeExceptionallyByToken($taskToken, new \Error('manually triggered encoded'));

        try {
            $simple->getResult();
            $this->fail('Workflow must fail');
        } catch (WorkflowFailedException $e) {
            $activityFailure = $e->getPrevious();
            $this->assertInstanceOf(ActivityFailure::class, $activityFailure);
            $this->assertInstanceOf(ApplicationFailure::class, $activityFailure->getPrevious());
            $this->assertSame('manually triggered encoded', $activityFailure->getPrevious()->getOriginalMessage());
        }

        $failures = [];
        foreach ($client->getWorkflowHistory($run->getExecution()) as $event) {
            $failures[] = match ($event->getEventType()) {
                EventType::EVENT_TYPE_ACTIVITY_TASK_FAILED => $event->getActivityTaskFailedEventAttributes()
                    ->getFailure(),
                EventType::EVENT_TYPE_WORKFLOW_EXECUTION_FAILED => $event->getWorkflowExecutionFailedEventAttributes()
                    ->getFailure()->getCause(),
                default => null,
            };
        }
        $failures = \array_values(\array_filter($failures));

        $this->assertCount(2, $failures);
        foreach ($failures as $failure) {
            $this->assertSame('Encoded failure', $failure->getMessage());
            $this->assertSame('', $failure->getStackTrace());
            $this->assertSame(
                'manually triggered encoded',
                DataConverter::createDefault()->fromPayload($failure->getEncodedAttributes(), 'array')['message'],
            );
        }
    }

    public function testCompleteAsyncActivityByTokenExceptionallyById()
    {
        $client = $this->createClient();
        $simple = $client->newUntypedWorkflowStub('AsyncActivityWorkflow');

        $e = $client->start($simple, 'hello world');
        $this->assertNotEmpty($e->getExecution()->getID());
        $this->assertNotEmpty($e->getExecution()->getRunID());

        sleep(2);
        $this->assertFileExists(ExternalActivityFixturePaths::tokenPath());
        $data = json_decode(file_get_contents(ExternalActivityFixturePaths::idPath()));
        unlink(ExternalActivityFixturePaths::tokenPath());
        unlink(ExternalActivityFixturePaths::idPath());

        $act = $client->newActivityCompletionClient();

        $act->completeExceptionally(
            $data->id,
            $data->runId,
            $data->activityId,
            new \Error('manually triggered 2')
        );

        try {
            $simple->getResult();
        } catch (WorkflowFailedException $e) {
            $this->assertInstanceOf(ActivityFailure::class, $e->getPrevious());
            $this->assertStringContainsString('AsyncActivityWorkflow', $e->getPrevious()->getMessage());

            $e = $e->getPrevious();

            $this->assertInstanceOf(ApplicationFailure::class, $e->getPrevious());
            $this->assertStringContainsString('manually triggered 2', $e->getPrevious()->getMessage());
        }
    }

    public function testHeartBeatByID()
    {
        $client = $this->createClient();
        $simple = $client->newUntypedWorkflowStub('AsyncActivityWorkflow');

        $e = $client->start($simple, 'hello world');
        $this->assertNotEmpty($e->getExecution()->getID());
        $this->assertNotEmpty($e->getExecution()->getRunID());

        sleep(1);
        $this->assertFileExists(ExternalActivityFixturePaths::tokenPath());
        $data = json_decode(file_get_contents(ExternalActivityFixturePaths::idPath()));
        unlink(ExternalActivityFixturePaths::tokenPath());
        unlink(ExternalActivityFixturePaths::idPath());

        $act = $client->newActivityCompletionClient();

        $act->recordHeartbeat(
            $data->id,
            $data->runId,
            $data->activityId,
            'heardbeatdata'
        );

        $r = new DescribeWorkflowExecutionRequest();
        $r->setExecution($simple->getExecution()->toProtoWorkflowExecution());
        $r->setNamespace('default');

        $d = $this->createClient()->getServiceClient()->DescribeWorkflowExecution($r);

        /** @var PendingActivityInfo $pa */
        $pa = $d->getPendingActivities()->offsetGet(0);
        $this->assertSame(
            json_encode('heardbeatdata'),
            $pa->getHeartbeatDetails()->getPayloads()->offsetGet(0)->getData()
        );

        $act->complete(
            $data->id,
            $data->runId,
            $data->activityId,
            'Completed Externally'
        );

        $simple->getResult(0);
    }

    public function testHeartBeatByToken()
    {
        $client = $this->createClient();
        $simple = $client->newUntypedWorkflowStub('AsyncActivityWorkflow');

        $e = $client->start($simple, 'hello world');
        $this->assertNotEmpty($e->getExecution()->getID());
        $this->assertNotEmpty($e->getExecution()->getRunID());

        sleep(1);
        $this->assertFileExists(ExternalActivityFixturePaths::tokenPath());
        $taskToken = file_get_contents(ExternalActivityFixturePaths::tokenPath());
        unlink(ExternalActivityFixturePaths::tokenPath());
        unlink(ExternalActivityFixturePaths::idPath());

        $act = $client->newActivityCompletionClient();

        $act->recordHeartbeatByToken($taskToken, 'heardbeatdata');

        $r = new DescribeWorkflowExecutionRequest();
        $r->setExecution($simple->getExecution()->toProtoWorkflowExecution());
        $r->setNamespace('default');

        $d = $this->createClient()->getServiceClient()->DescribeWorkflowExecution($r);

        /** @var PendingActivityInfo $pa */
        $pa = $d->getPendingActivities()->offsetGet(0);
        $this->assertSame(
            json_encode('heardbeatdata'),
            $pa->getHeartbeatDetails()->getPayloads()->offsetGet(0)->getData()
        );

        $act->completeByToken($taskToken, 'Completed Externally');
        $simple->getResult(0);
    }

//    public function testCanceledActivityInWorkflow()
//    {
//        $client = $this->createClient();
//        $w = $client->newWorkflowStub(CanceledHeartbeatWorkflow::class);
//
//        /** @var WorkflowStubInterface $r */
//        $r = $w->startAsync();
//        sleep(1);
//
//        $uw = $client->newUntypedWorkflowStub('CanceledHeartbeatWorkflow')->setExecution($r->getExecution());
//        $uw->cancel();
//
//        try {
//            $r->getResult();
//            $this->fail('unreachable');
//        } catch (WorkflowFailedException $e) {
//            $this->assertInstanceOf(CanceledFailure::class, $e->getPrevious());
//        }
//    }
}
