<?php

declare(strict_types=1);

use Psr\Log\NullLogger;
use Temporal\DataConverter\DataConverter;
use Temporal\Worker\Transport\Command\Client\Request;
use Temporal\Worker\Transport\CommandBatch;
use Temporal\Worker\Transport\HostConnectionInterface;
use Temporal\Worker\Transport\RoadRunner;
use Temporal\Worker\WorkerOptions;
use Temporal\WorkerFactory;

require __DIR__ . '/vendor/autoload.php';
require __DIR__ . '/../../php/worker/FrameReader.php';
require __DIR__ . '/FakeActivities.php';

\error_reporting(\E_ALL & ~\E_DEPRECATED);

final class Recorder implements HostConnectionInterface
{
    private array $events = [];

    public function __construct(
        private readonly HostConnectionInterface $host,
        private readonly FrameReader $reader,
        private readonly string $file,
    ) {}

    public function waitBatch(): ?CommandBatch
    {
        $batch = $this->host->waitBatch();
        $this->events = $batch === null ? [] : $this->reader->events($batch->messages);

        return $batch;
    }

    public function send(string $frame): void
    {
        if ($this->events !== []) {
            $record = ['events' => $this->events, 'commands' => $this->reader->commands($frame)];
            \file_put_contents($this->file, \json_encode($record, \JSON_THROW_ON_ERROR) . "\n", \FILE_APPEND);
        }
        $this->host->send($frame);
    }

    public function error(\Throwable $error): void
    {
        $this->host->error($error);
    }
}

Request::resetLastId(0);
$factory = WorkerFactory::create();
$factory->newWorker('model', WorkerOptions::new()->withStickyScheduleToStartTimeout('1 hour'), logger: new NullLogger())
    ->registerWorkflowTypes(...\explode(',', $_SERVER['MODEL_WORKFLOW']))
    ->registerActivity(FakeActivities::class)
    ->registerActivity(FakeSubscriptionActivities::class);
$factory->run(new Recorder(RoadRunner::create(), new FrameReader(DataConverter::createDefault()), $_SERVER['MODEL_TRACE']));
