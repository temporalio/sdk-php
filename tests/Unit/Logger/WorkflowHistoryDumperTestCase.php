<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Logger;

use Google\Protobuf\Timestamp;
use Temporal\Api\Enums\V1\EventType;
use Temporal\Api\Enums\V1\WorkflowTaskFailedCause;
use Temporal\Api\Failure\V1\ApplicationFailureInfo;
use Temporal\Api\Failure\V1\Failure;
use Temporal\Api\History\V1\History;
use Temporal\Api\History\V1\HistoryEvent;
use Temporal\Api\History\V1\StartChildWorkflowExecutionFailedEventAttributes;
use Temporal\Api\History\V1\WorkflowExecutionFailedEventAttributes;
use Temporal\Api\Workflowservice\V1\GetWorkflowExecutionHistoryResponse;
use Temporal\Client\Common\Paginator;
use Temporal\Client\Workflow\WorkflowExecutionHistory;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Testing\Transcript\MalformedTranscriptException;
use Temporal\Testing\Transcript\TranscriptLine;
use Temporal\Testing\Transcript\TranscriptReader;
use Temporal\Testing\Transcript\TranscriptSection;
use Temporal\Testing\Transcript\TranscriptWriter;
use Temporal\Testing\Transcript\WorkflowHistoryDumper;
use Temporal\Workflow\WorkflowExecution;

#[\Testo\Codecov\Covers(WorkflowHistoryDumper::class)]
final class WorkflowHistoryDumperTestCase
{
    use TranscriptTestSupport;


    #[\Testo\Test]
    public function testWritesHistorySkippedMetaWhenArgsAreEmpty(): void
    {
        $writer = $this->newWriter('empty.log');
        $client = \JMac\Testing\Double::for(WorkflowClientInterface::class);
        $client->expects('getWorkflowHistory')->never();

        (new WorkflowHistoryDumper())->dump($writer, $client, []);
        $writer->flush();

        $meta = $this->readMeta();
        \Testo\Assert::count($meta, 1);
        \Testo\Assert::same($meta[0]->attributes['event'], 'history_skipped');
        \Testo\Assert::same($meta[0]->attributes['reason'], 'no_executions_inspected');
    }

    #[\Testo\Test]
    public function testWritesHistorySkippedWhenNoStubsPresent(): void
    {
        $writer = $this->newWriter('nonstub.log');
        $client = \JMac\Testing\Double::for(WorkflowClientInterface::class);
        $client->expects('getWorkflowHistory')->never();

        (new WorkflowHistoryDumper())->dump($writer, $client, ['just-a-string', 42, new \stdClass()]);
        $writer->flush();

        $meta = $this->readMeta();
        \Testo\Assert::same($meta[0]->attributes['event'], 'history_skipped');
    }

    #[\Testo\Test]
    public function testWritesHistoryEventsAndDumpedMetaForSingleExecution(): void
    {
        $writer = $this->newWriter('single.log');
        $execution = new WorkflowExecution('wf-1', 'run-1');
        $stub = \JMac\Testing\Double::for(WorkflowStubInterface::class);
        $stub->allows('getExecution')->returns($execution);

        $events = [
            $this->newEvent(1, EventType::EVENT_TYPE_WORKFLOW_EXECUTION_STARTED, 1700000000, 123),
            $this->newEvent(2, EventType::EVENT_TYPE_WORKFLOW_TASK_SCHEDULED, 1700000001, 456),
        ];
        $client = \JMac\Testing\Double::for(WorkflowClientInterface::class);
        $client->allows('getWorkflowHistory')->returns($this->makeHistory($events));

        (new WorkflowHistoryDumper())->dump($writer, $client, [$stub]);
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $history = $reader->findBySection(TranscriptSection::HISTORY);
        \Testo\Assert::count($history, 2);
        \Testo\Assert::same($history[0]->attributes['event_id'], 1);
        \Testo\Assert::same($history[0]->attributes['event_type'], 'EVENT_TYPE_WORKFLOW_EXECUTION_STARTED');
        \Testo\Assert::same($history[0]->attributes['workflow_id'], 'wf-1');
        \Testo\Assert::same($history[0]->attributes['run_id'], 'run-1');
        \Testo\Assert::same($history[0]->attributes['event_time'], '1700000000.000000123');
        \Testo\Assert::same($history[1]->attributes['event_id'], 2);

        $dumpedMetas = \array_values(\array_filter(
            $reader->findBySection(TranscriptSection::META),
            static fn(TranscriptLine $line): bool => ($line->attributes['event'] ?? null) === 'history_dumped',
        ));
        \Testo\Assert::count($dumpedMetas, 1);
        \Testo\Assert::same($dumpedMetas[0]->attributes['workflow_id'], 'wf-1');
        \Testo\Assert::same($dumpedMetas[0]->attributes['event_count'], 2);
    }

    #[\Testo\Test]
    public function testDeduplicatesExecutionsWithSameIdAndRunId(): void
    {
        $writer = $this->newWriter('dedup.log');
        $execution = new WorkflowExecution('wf-dup', 'run-1');
        $stubA = \JMac\Testing\Double::for(WorkflowStubInterface::class);
        $stubA->allows('getExecution')->returns($execution);
        $stubB = \JMac\Testing\Double::for(WorkflowStubInterface::class);
        $stubB->allows('getExecution')->returns(new WorkflowExecution('wf-dup', 'run-1'));

        $client = \JMac\Testing\Double::for(WorkflowClientInterface::class);
        $client->expects('getWorkflowHistory')->times(1)->returns($this->makeHistory([
            $this->newEvent(1, EventType::EVENT_TYPE_WORKFLOW_EXECUTION_STARTED),
        ]));

        (new WorkflowHistoryDumper())->dump($writer, $client, [$stubA, $stubB]);
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $dumpedMetas = \array_values(\array_filter(
            $reader->findBySection(TranscriptSection::META),
            static fn(TranscriptLine $line): bool => ($line->attributes['event'] ?? null) === 'history_dumped',
        ));
        \Testo\Assert::count($dumpedMetas, 1, 'Same execution id+runId should be dumped once');
    }

    #[\Testo\Test]
    public function testDumpsBothExecutionsWhenSameIdButDifferentRunId(): void
    {
        $writer = $this->newWriter('two-runs.log');
        $stubA = \JMac\Testing\Double::for(WorkflowStubInterface::class);
        $stubA->allows('getExecution')->returns(new WorkflowExecution('wf-retry', 'run-1'));
        $stubB = \JMac\Testing\Double::for(WorkflowStubInterface::class);
        $stubB->allows('getExecution')->returns(new WorkflowExecution('wf-retry', 'run-2'));

        $client = \JMac\Testing\Double::for(WorkflowClientInterface::class);
        $client->expects('getWorkflowHistory')->times(2)->returns($this->makeHistory([$this->newEvent(1, EventType::EVENT_TYPE_WORKFLOW_EXECUTION_STARTED)]), $this->makeHistory([$this->newEvent(1, EventType::EVENT_TYPE_WORKFLOW_EXECUTION_STARTED)]));

        (new WorkflowHistoryDumper())->dump($writer, $client, [$stubA, $stubB]);
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $dumpedMetas = \array_values(\array_filter(
            $reader->findBySection(TranscriptSection::META),
            static fn(TranscriptLine $line): bool => ($line->attributes['event'] ?? null) === 'history_dumped',
        ));
        \Testo\Assert::count($dumpedMetas, 2);
        $runIds = \array_map(static fn(TranscriptLine $line): mixed => $line->attributes['run_id'], $dumpedMetas);
        \Testo\Assert::array($runIds)->sameElementsAs(['run-1', 'run-2']);
    }

    #[\Testo\Test]
    public function testWritesHistoryErrorWhenClientThrows(): void
    {
        $writer = $this->newWriter('err.log');
        $stub = \JMac\Testing\Double::for(WorkflowStubInterface::class);
        $stub->allows('getExecution')->returns(new WorkflowExecution('wf-err', 'run-x'));

        $client = \JMac\Testing\Double::for(WorkflowClientInterface::class);
        $client->allows('getWorkflowHistory')->throws(new \RuntimeException('temporal-unreachable'));

        (new WorkflowHistoryDumper())->dump($writer, $client, [$stub]);
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $errors = $reader->findBySection(TranscriptSection::HISTORY_ERROR);
        \Testo\Assert::count($errors, 1);
        \Testo\Assert::same($errors[0]->attributes['workflow_id'], 'wf-err');
        \Testo\Assert::same($errors[0]->attributes['class'], \RuntimeException::class);
        \Testo\Assert::same($errors[0]->payload['message'], 'temporal-unreachable');

        $dumped = \array_filter(
            $reader->findBySection(TranscriptSection::META),
            static fn(TranscriptLine $line): bool => ($line->attributes['event'] ?? null) === 'history_dumped',
        );
        \Testo\Assert::blank($dumped);
    }

    #[\Testo\Test]
    public function testEnrichesHistoryEntriesWithDeltaMsAndFailureSummary(): void
    {
        $writer = $this->newWriter('enrich.log');
        $stub = \JMac\Testing\Double::for(WorkflowStubInterface::class);
        $stub->allows('getExecution')->returns(new WorkflowExecution('wf-1', 'run-1'));

        $start = $this->newEvent(1, EventType::EVENT_TYPE_WORKFLOW_EXECUTION_STARTED, 1700000000, 0);
        $failed = $this->newEvent(2, EventType::EVENT_TYPE_WORKFLOW_EXECUTION_FAILED, 1700000000, 250_000_000);
        $failed->setWorkflowExecutionFailedEventAttributes(
            (new WorkflowExecutionFailedEventAttributes())->setFailure(
                (new Failure())
                    ->setMessage('Should not be called')
                    ->setSource('PHP_SDK')
                    ->setApplicationFailureInfo(
                        (new ApplicationFailureInfo())->setType('Exception'),
                    ),
            ),
        );

        $client = \JMac\Testing\Double::for(WorkflowClientInterface::class);
        $client->allows('getWorkflowHistory')->returns($this->makeHistory([$start, $failed]));

        (new WorkflowHistoryDumper())->dump($writer, $client, [$stub]);
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $history = $reader->findBySection(TranscriptSection::HISTORY);
        \Testo\Assert::count($history, 2);
        \Testo\Assert::same($history[0]->attributes['delta_ms'], 0);
        \Testo\Assert::same($history[1]->attributes['delta_ms'], 250);
        \Testo\Assert::same($history[1]->attributes['failure_kind'], 'application_failure_info');
        \Testo\Assert::same($history[1]->attributes['failure_message'], 'Should not be called');
        \Testo\Assert::array($history[0]->attributes)->doesNotHaveKeys('failure_kind');
        \Testo\Assert::array($history[0]->attributes)->doesNotHaveKeys('cause');
    }

    #[\Testo\Test]
    public function testRecordsCauseAttributeForChildWorkflowStartFailure(): void
    {
        $writer = $this->newWriter('cause.log');
        $stub = \JMac\Testing\Double::for(WorkflowStubInterface::class);
        $stub->allows('getExecution')->returns(new WorkflowExecution('wf-c', 'run-c'));

        $event = $this->newEvent(7, EventType::EVENT_TYPE_START_CHILD_WORKFLOW_EXECUTION_FAILED, 1700000000, 0);
        $event->setStartChildWorkflowExecutionFailedEventAttributes(
            (new StartChildWorkflowExecutionFailedEventAttributes())
                ->setCause(WorkflowTaskFailedCause::WORKFLOW_TASK_FAILED_CAUSE_WORKFLOW_WORKER_UNHANDLED_FAILURE),
        );

        $client = \JMac\Testing\Double::for(WorkflowClientInterface::class);
        $client->allows('getWorkflowHistory')->returns($this->makeHistory([$event]));

        (new WorkflowHistoryDumper())->dump($writer, $client, [$stub]);
        $writer->flush();

        $reader = new TranscriptReader($this->directory);
        $history = $reader->findBySection(TranscriptSection::HISTORY);
        \Testo\Assert::count($history, 1);
        \Testo\Assert::array($history[0]->attributes)->hasKeys('cause');
        \Testo\Assert::same((string) $history[0]->attributes['cause'], (string) WorkflowTaskFailedCause::WORKFLOW_TASK_FAILED_CAUSE_WORKFLOW_WORKER_UNHANDLED_FAILURE);
        \Testo\Assert::array($history[0]->attributes)->doesNotHaveKeys('failure_kind');
    }

    private function newWriter(string $name): TranscriptWriter
    {
        return new TranscriptWriter($this->directory . '/' . $name);
    }

    /**
     * @return list<TranscriptLine>
     */
    private function readMeta(): array
    {
        $reader = new TranscriptReader($this->directory);
        return \array_values(\array_filter(
            $reader->findBySection(TranscriptSection::META),
            static fn(TranscriptLine $line): bool => ($line->attributes['event'] ?? null) !== 'writer_initialized',
        ));
    }

    private function newEvent(int $id, int $type, ?int $seconds = null, int $nanos = 0): HistoryEvent
    {
        $event = new HistoryEvent();
        $event->setEventId($id);
        $event->setEventType($type);
        if ($seconds !== null) {
            $timestamp = new Timestamp();
            $timestamp->setSeconds($seconds);
            $timestamp->setNanos($nanos);
            $event->setEventTime($timestamp);
        }
        return $event;
    }

    /**
     * @param list<HistoryEvent> $events
     */
    private function makeHistory(array $events): WorkflowExecutionHistory
    {
        $history = new History();
        $history->setEvents($events);
        $response = new GetWorkflowExecutionHistoryResponse();
        $response->setHistory($history);
        $generator = (static function () use ($response): \Generator {
            yield [$response];
        })();
        return new WorkflowExecutionHistory(Paginator::createFromGenerator($generator, null));
    }
}
