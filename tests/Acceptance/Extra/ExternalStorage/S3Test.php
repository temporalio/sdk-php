<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\ExternalStorage\S3;

use Aws\S3\S3Client;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;
use Temporal\Activity\ActivityOptions;
use Temporal\Api\Enums\V1\EventType;
use Temporal\Client\ClientOptions;
use Temporal\Client\WorkflowClient;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\DataConverter\ExternalStorage\ExternalStorageOptions;
use Temporal\DataConverter\ExternalStorage\S3\AwsS3Client;
use Temporal\DataConverter\ExternalStorage\S3\S3StorageDriver;
use Temporal\Internal\ExternalStorage\PayloadWalker;
use Temporal\Internal\ExternalStorage\ReferencePayload;
use Temporal\Tests\Acceptance\App\Runtime\Feature;
use Temporal\Tests\Acceptance\App\Runtime\RoadRunnerOptionsProvider;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class S3Test extends TestCase implements RoadRunnerOptionsProvider
{
    private const THRESHOLD = 1024;
    private const SIZE = 4096;

    public static function roadRunnerOptions(): array
    {
        return [
            'temporal.external_storage.payload_size_threshold=' . self::THRESHOLD,
            'temporal.external_storage.s3.bucket=' . self::env('TEMPORAL_S3_BUCKET'),
            'temporal.external_storage.s3.endpoint=' . self::env('TEMPORAL_S3_ENDPOINT'),
            'temporal.external_storage.s3.force_path_style=true',
        ];
    }

    #[Test]
    public function clientAndWorkerExchangePayloadsThroughTheBucket(
        WorkflowClientInterface $defaultClient,
        State $runtime,
        Feature $feature,
    ): void {
        $bucket = self::env('TEMPORAL_S3_BUCKET');
        $s3 = new S3Client([
            'region' => self::env('AWS_REGION'),
            'endpoint' => self::env('TEMPORAL_S3_ENDPOINT'),
            'use_path_style_endpoint' => true,
            'credentials' => [
                'key' => self::env('AWS_ACCESS_KEY_ID'),
                'secret' => self::env('AWS_SECRET_ACCESS_KEY'),
            ],
        ]);
        if (!$s3->doesBucketExistV2($bucket)) {
            $s3->createBucket(['Bucket' => $bucket]);
        }

        $client = WorkflowClient::create(
            serviceClient: $defaultClient->getServiceClient(),
            options: (new ClientOptions())
                ->withNamespace($runtime->namespace)
                ->withExternalStorage(new ExternalStorageOptions(
                    [new S3StorageDriver(new AwsS3Client($s3), $bucket)],
                    payloadSizeThreshold: self::THRESHOLD,
                )),
        );
        $input = \str_repeat('i', self::SIZE);
        $signal = \str_repeat('s', self::SIZE);
        $update = \str_repeat('u', self::SIZE);
        $stub = $client->newUntypedWorkflowStub(
            'Extra_ExternalStorage_S3',
            WorkflowOptions::new()
                ->withTaskQueue($feature->taskQueue)
                ->withWorkflowExecutionTimeout('1 minute'),
        );

        $client->start($stub, $input);

        self::assertSame($input, $stub->query('input')->getValue(0, 'string'));
        self::assertSame($update, $stub->update('echo', $update)->getValue(0, 'string'));
        $stub->signal('finish', $signal);
        self::assertSame(
            [$input, \str_repeat('a', self::SIZE), \str_repeat('c', self::SIZE), $signal],
            $stub->getResult('array', 30),
        );

        $references = [];
        foreach ($defaultClient->getWorkflowHistory($stub->getExecution()) as $event) {
            foreach (PayloadWalker::collect($event) as $payload) {
                if (!ReferencePayload::isReference($payload)) {
                    self::assertLessThan(self::THRESHOLD, \strlen($payload->serializeToString()));
                    continue;
                }

                $type = EventType::name($event->getEventType());
                $references[$type] = ($references[$type] ?? 0) + 1;

                $reference = ReferencePayload::parse($payload);
                $claim = \iterator_to_array($reference->getClaimData());
                self::assertSame(S3StorageDriver::DEFAULT_NAME, $reference->getDriverName());
                self::assertSame($bucket, $claim['bucket']);
                $object = (string) $s3->getObject(['Bucket' => $bucket, 'Key' => $claim['key']])['Body'];
                self::assertSame($claim['hash_value'], \hash('sha256', $object));
            }
        }

        \ksort($references);
        self::assertSame([
            'EVENT_TYPE_ACTIVITY_TASK_COMPLETED' => 1,
            'EVENT_TYPE_ACTIVITY_TASK_SCHEDULED' => 1,
            'EVENT_TYPE_CHILD_WORKFLOW_EXECUTION_COMPLETED' => 1,
            'EVENT_TYPE_START_CHILD_WORKFLOW_EXECUTION_INITIATED' => 1,
            'EVENT_TYPE_WORKFLOW_EXECUTION_COMPLETED' => 1,
            'EVENT_TYPE_WORKFLOW_EXECUTION_SIGNALED' => 1,
            'EVENT_TYPE_WORKFLOW_EXECUTION_STARTED' => 1,
            'EVENT_TYPE_WORKFLOW_EXECUTION_UPDATE_ACCEPTED' => 1,
            'EVENT_TYPE_WORKFLOW_EXECUTION_UPDATE_COMPLETED' => 1,
        ], $references);
    }

    private static function env(string $name): string
    {
        $value = \getenv($name);
        if (!\is_string($value) || $value === '') {
            self::fail("Set $name to run the external storage acceptance test.");
        }

        return $value;
    }
}

#[WorkflowInterface]
class FeatureWorkflow
{
    private string $input = '';
    private ?string $signal = null;

    #[WorkflowMethod('Extra_ExternalStorage_S3')]
    public function run(string $input)
    {
        $this->input = $input;
        $activity = Workflow::newActivityStub(
            EchoActivity::class,
            ActivityOptions::new()->withScheduleToCloseTimeout('1 minute'),
        );

        $fromActivity = yield $activity->echo(\str_repeat('a', \strlen($input)));
        $fromChild = yield Workflow::newChildWorkflowStub(ChildWorkflow::class)->run(\str_repeat('c', \strlen($input)));
        yield Workflow::await(fn(): bool => $this->signal !== null);

        return [$input, $fromActivity, $fromChild, $this->signal];
    }

    #[QueryMethod('input')]
    public function input(): string
    {
        return $this->input;
    }

    #[UpdateMethod('echo')]
    public function echo(string $value): string
    {
        return $value;
    }

    #[SignalMethod('finish')]
    public function finish(string $value): void
    {
        $this->signal = $value;
    }
}

#[WorkflowInterface]
class ChildWorkflow
{
    #[WorkflowMethod('Extra_ExternalStorage_S3_Child')]
    public function run(string $value)
    {
        return $value;
    }
}

#[ActivityInterface(prefix: 'Extra_ExternalStorage_S3.')]
class EchoActivity
{
    #[ActivityMethod]
    public function echo(string $value): string
    {
        return $value;
    }
}
