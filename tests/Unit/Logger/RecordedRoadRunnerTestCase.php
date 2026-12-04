<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Logger;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\TestCase;
use RoadRunner\Temporal\DTO\V1\Frame;
use RoadRunner\Temporal\DTO\V1\Message;
use Temporal\Testing\Replay\RecordedRoadRunner;
use Temporal\Testing\Transcript\RecordingHost;
use Temporal\Testing\Transcript\TranscriptReader;
use Temporal\Testing\Transcript\TranscriptWriter;
use Temporal\Tests\Workflow\EmptyWorkflow;
use Temporal\Worker\Transport\Command\Client\Request;
use Temporal\WorkerFactory;

#[CoversClass(RecordingHost::class)]
#[CoversClass(RecordedRoadRunner::class)]
final class RecordedRoadRunnerTestCase extends TestCase
{
    use TranscriptTestSupport;

    private const RR_ID = 'rr-id';

    public function testReplayOfTranscriptSendsRecordedFrames(): void
    {
        $codec = $_SERVER['RR_CODEC'] ?? null;
        $_SERVER['RR_CODEC'] = 'protobuf';
        try {
            $original = new RecordedRoadRunner(self::workflowBatches(), 5000);
            $writer = new TranscriptWriter($this->directory . '/worker.log');
            self::createFactory()->run(new RecordingHost($original, $writer));
            $writer->flush();

            $replay = RecordedRoadRunner::fromTranscript((new TranscriptReader($this->directory))->getLines(), \getmypid());
            Request::resetLastId(1);
            self::createFactory()->run($replay);
        } finally {
            $_SERVER['RR_CODEC'] = $codec;
        }

        self::assertCount(2, $replay->outputs);
        self::assertSame($original->outputs, $replay->outputs);
    }

    public function testTranscriptWithoutHostRecordingIsRejected(): void
    {
        $writer = new TranscriptWriter($this->directory . '/worker.log');
        $writer->writeWireInbound('frame', [], 1);
        $writer->flush();

        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage(\sprintf('The transcript has no host recording of the process %d', \getmypid()));

        RecordedRoadRunner::fromTranscript((new TranscriptReader($this->directory))->getLines(), \getmypid());
    }

    /**
     * @return list<array{string, string}>
     */
    private static function workflowBatches(): array
    {
        $info = ['info' => [
            'WorkflowExecution' => ['ID' => 'workflow-id', 'RunID' => 'run-id'],
            'WorkflowType' => ['Name' => 'EmptyWorkflow'],
            'TaskQueue' => WorkerFactory::DEFAULT_TASK_QUEUE,
            'Namespace' => 'default',
            'Attempt' => 1,
        ]];
        $start = (new Message())->setCommand('StartWorkflow')->setOptions(\json_encode($info))->setRunId(self::RR_ID);
        $destroy = (new Message())->setCommand('DestroyWorkflow')->setOptions(\json_encode(['runId' => 'run-id']))->setRunId(self::RR_ID);
        $headers = \json_encode(['taskQueue' => WorkerFactory::DEFAULT_TASK_QUEUE, 'tickTime' => '2027-01-15T08:00:00Z', 'rr_id' => self::RR_ID]);

        return [
            [(new Frame())->setMessages([$start])->serializeToString(), $headers],
            [(new Frame())->setMessages([$destroy])->serializeToString(), $headers],
        ];
    }

    private static function createFactory(): WorkerFactory
    {
        $factory = WorkerFactory::create();
        $factory->newWorker()->registerWorkflowTypes(EmptyWorkflow::class);

        return $factory;
    }
}
