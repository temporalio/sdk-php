<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario;

use Symfony\Component\Filesystem\Filesystem;
use Temporal\Testing\Replay\RecordedRoadRunner;
use Temporal\Testing\Transcript\RecordingHost;
use Temporal\Testing\Transcript\TranscriptLine;
use Temporal\Testing\Transcript\TranscriptReader;
use Temporal\Testing\Transcript\TranscriptWriter;
use Temporal\Worker\Transport\HostConnectionInterface;

final class ScenarioRecorder
{
    public static function recording(Scenario $scenario): RecordedRoadRunner
    {
        return RecordedRoadRunner::fromTranscript(self::record(new SimulatedRoadRunner($scenario)), \getmypid());
    }

    /**
     * @return list<TranscriptLine>
     */
    public static function record(HostConnectionInterface $host): array
    {
        $directory = \sys_get_temp_dir() . '/scenario-' . \uniqid('', true);
        $writer = new TranscriptWriter($directory . '/worker.log');
        ScenarioWorkerFactory::create()->run(new RecordingHost($host, $writer));
        $writer->flush();
        $lines = (new TranscriptReader($directory))->getLines();
        (new Filesystem())->remove($directory);

        return $lines;
    }
}
