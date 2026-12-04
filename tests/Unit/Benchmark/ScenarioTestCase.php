<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Benchmark;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RoadRunner\Temporal\DTO\V1\Frame;
use Temporal\Testing\Replay\RecordedRoadRunner;
use Temporal\Testing\Transcript\TranscriptLine;
use Temporal\Testing\Transcript\TranscriptSection;
use Temporal\Tests\Benchmark\Scenario\ActivityTask;
use Temporal\Tests\Benchmark\Scenario\Scenario;
use Temporal\Tests\Benchmark\Scenario\ScenarioRecorder;
use Temporal\Tests\Benchmark\Scenario\Scenarios;
use Temporal\Tests\Benchmark\Scenario\ScenarioWorkerFactory;
use Temporal\Tests\Benchmark\Scenario\SimulatedRoadRunner;

final class ScenarioTestCase extends TestCase
{
    private const REPLAYS = 2;

    private mixed $codec;

    public static function provideScenarios(): iterable
    {
        foreach (Scenarios::all() as $name => $scenario) {
            yield $name => [$scenario];
        }
    }

    #[DataProvider('provideScenarios')]
    public function testReplaySendsRecordedFrames(Scenario $scenario): void
    {
        $simulation = new SimulatedRoadRunner($scenario);
        $lines = ScenarioRecorder::record($simulation);
        $recording = RecordedRoadRunner::fromTranscript($lines, \getmypid());
        $factory = ScenarioWorkerFactory::create();

        self::assertSame($scenario->outcome, $simulation->outcome);
        for ($replay = 0; $replay < self::REPLAYS; $replay++) {
            $host = clone $recording;
            $factory->run($host);
            self::assertSame(self::withoutStackTraces(self::outboundFrames($lines)), self::withoutStackTraces($host->outputs));
        }
    }

    public function testActivityTaskCompletes(): void
    {
        $host = ActivityTask::recording();
        ScenarioWorkerFactory::create()->run($host);

        $reply = new Frame();
        $reply->mergeFromString($host->outputs[0]);
        self::assertCount(1, $host->outputs);
        self::assertFalse($reply->getMessages()[0]->hasFailure());
    }

    #[\Override]
    protected function setUp(): void
    {
        $this->codec = $_SERVER['RR_CODEC'] ?? null;
    }

    #[\Override]
    protected function tearDown(): void
    {
        $_SERVER['RR_CODEC'] = $this->codec;
    }

    /**
     * @param list<TranscriptLine> $lines
     * @return list<string>
     */
    private static function outboundFrames(array $lines): array
    {
        $frames = [];
        foreach ($lines as $line) {
            if ($line->section === TranscriptSection::WIRE_OUTBOUND) {
                $frames[] = \base64_decode($line->payload['frame']);
            }
        }

        return $frames;
    }

    /**
     * @param list<string> $frames
     * @return list<string>
     */
    private static function withoutStackTraces(array $frames): array
    {
        $result = [];
        foreach ($frames as $frame) {
            $decoded = new Frame();
            $decoded->mergeFromString($frame);
            foreach ($decoded->getMessages() as $message) {
                for ($failure = $message->getFailure(); $failure !== null; $failure = $failure->getCause()) {
                    $failure->setStackTrace('');
                }
            }
            $result[] = $decoded->serializeToString();
        }

        return $result;
    }
}
