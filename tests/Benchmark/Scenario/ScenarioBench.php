<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario;

use PhpBench\Attributes\BeforeMethods;
use PhpBench\Attributes\Iterations;
use PhpBench\Attributes\ParamProviders;
use PhpBench\Attributes\Revs;
use PhpBench\Attributes\Warmup;
use Temporal\Testing\Replay\RecordedRoadRunner;
use Temporal\WorkerFactory;

final class ScenarioBench
{
    private WorkerFactory $factory;
    private RecordedRoadRunner $recording;

    public function provideScenarios(): iterable
    {
        foreach (\array_keys(Scenarios::all()) as $name) {
            yield $name => ['scenario' => $name];
        }
    }

    public function provideLongHistories(): iterable
    {
        foreach (\array_keys(Scenarios::longHistories()) as $name) {
            yield $name => ['scenario' => $name];
        }
    }

    public function prepareScenario(array $params): void
    {
        $this->factory = ScenarioWorkerFactory::create();
        $this->recording = ScenarioRecorder::recording(Scenarios::get($params['scenario']));
    }

    public function prepareActivityTask(): void
    {
        $this->factory = ScenarioWorkerFactory::create();
        $this->recording = ActivityTask::recording();
    }

    #[BeforeMethods('prepareScenario')]
    #[ParamProviders('provideScenarios')]
    #[Revs(100)]
    #[Iterations(10)]
    #[Warmup(10)]
    public function benchScenario(): void
    {
        $this->factory->run(clone $this->recording);
    }

    #[BeforeMethods('prepareScenario')]
    #[ParamProviders('provideLongHistories')]
    #[Revs(3)]
    #[Iterations(10)]
    #[Warmup(1)]
    public function benchLongHistory(): void
    {
        $this->factory->run(clone $this->recording);
    }

    #[BeforeMethods('prepareActivityTask')]
    #[Revs(100)]
    #[Iterations(10)]
    #[Warmup(10)]
    public function benchActivityTask(): void
    {
        $this->factory->run(clone $this->recording);
    }
}
