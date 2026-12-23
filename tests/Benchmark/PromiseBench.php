<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark;

use PhpBench\Attributes\Iterations;
use PhpBench\Attributes\ParamProviders;
use PhpBench\Attributes\Revs;
use PhpBench\Attributes\Warmup;
use React\Promise\Deferred;
use Temporal\Promise;

#[ParamProviders('provideCounts')]
#[Revs(200)]
#[Iterations(50)]
#[Warmup(200)]
final class PromiseBench
{
    public function provideCounts(): iterable
    {
        yield '1 promise' => ['count' => 1];
        yield '10 promises' => ['count' => 10];
        yield '100 promises' => ['count' => 100];
    }

    public function benchAll(array $params): void
    {
        $deferreds = $this->createDeferreds($params['count']);
        Promise::all($this->getPromises($deferreds));
        $this->resolve($deferreds);
    }

    public function benchMap(array $params): void
    {
        $deferreds = $this->createDeferreds($params['count']);
        Promise::map($this->getPromises($deferreds), static fn(int $value): int => $value);
        $this->resolve($deferreds);
    }

    public function benchSome(array $params): void
    {
        $deferreds = $this->createDeferreds($params['count']);
        Promise::some($this->getPromises($deferreds), $params['count']);
        $this->resolve($deferreds);
    }

    public function benchReduce(array $params): void
    {
        $deferreds = $this->createDeferreds($params['count']);
        Promise::reduce($this->getPromises($deferreds), static fn(int $carry, int $value): int => $carry + $value, 0);
        $this->resolve($deferreds);
    }

    private function createDeferreds(int $count): array
    {
        $deferreds = [];
        for ($i = 0; $i < $count; $i++) {
            $deferreds[] = new Deferred();
        }

        return $deferreds;
    }

    private function getPromises(array $deferreds): array
    {
        return \array_map(static fn(Deferred $deferred) => $deferred->promise(), $deferreds);
    }

    private function resolve(array $deferreds): void
    {
        foreach ($deferreds as $deferred) {
            $deferred->resolve(1);
        }
    }
}
