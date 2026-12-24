<?php

declare(strict_types=1);

namespace Temporal\Twa;

final class World
{
    public static function of(string $class): self
    {
        return new self();
    }

    public function withArguments(string $name, mixed ...$arguments): self
    {
        return $this;
    }

    public function withResults(string $name, mixed ...$results): self
    {
        return $this;
    }

    public function withNoResult(string $name): self
    {
        return $this;
    }

    public function withFailures(string $name, string|array ...$failures): self
    {
        return $this;
    }

    public function withSignals(string $name, array ...$arguments): self
    {
        return $this;
    }

    public function withUpdates(string $name, array ...$arguments): self
    {
        return $this;
    }

    public function withCancellation(): self
    {
        return $this;
    }

    public function withLostAttempts(int $count): self
    {
        return $this;
    }

    public function withMaxMessages(int $count): self
    {
        return $this;
    }

    public function withBatchSize(int $size): self
    {
        return $this;
    }

    public function withMaxOperations(int $count): self
    {
        return $this;
    }

    public function onlyArguments(string ...$names): self
    {
        return $this;
    }

    public function onlyFailures(string $name, string|array ...$failures): self
    {
        return $this;
    }

    public function withoutFailures(string ...$names): self
    {
        return $this;
    }

    public function onlyResults(string $name, mixed ...$results): self
    {
        return $this;
    }

    public function withoutResults(string ...$names): self
    {
        return $this;
    }

    public function onlySignals(string $name, array ...$arguments): self
    {
        return $this;
    }

    public function withoutSignals(string ...$names): self
    {
        return $this;
    }

    public function onlyUpdates(string $name, array ...$arguments): self
    {
        return $this;
    }

    public function withoutUpdates(string ...$names): self
    {
        return $this;
    }

    public function withoutCancellation(): self
    {
        return $this;
    }

    public function withoutLostAttempts(): self
    {
        return $this;
    }

    public function atMostMessages(int $count): self
    {
        return $this;
    }

    public function atMostBatchSize(int $size): self
    {
        return $this;
    }

    public function atMostLostAttempts(int $count): self
    {
        return $this;
    }

    public function atMostOperations(int $count): self
    {
        return $this;
    }

    public function assertAlways(Expression $test): void
    {
    }

    public function assertNever(Expression $test): void
    {
    }

    public function assertWhen(Expression $condition, Expression $then): void
    {
    }

    public function assertEventually(Expression $test): void
    {
    }

    public function assertLeadsTo(Expression $from, Expression $to): void
    {
    }

    public function assertReachable(Expression $test): void
    {
    }

    public function assertStep(Expression $from, Expression $to): void
    {
    }

    public function assertNoStep(Expression $from, Expression $to): void
    {
    }

    public function assertPrecedes(Expression $first, Expression $then): void
    {
    }

    public function assertCompensated(string $action, string $compensation): void
    {
    }

    public function assertCanFinish(): void
    {
    }

    public function assertFinishes(): void
    {
    }

    public function assertNoOpenOperationAtTheEnd(): void
    {
    }

    public function assertNoPhpError(): void
    {
    }

    public function assertHandlersFinishAtTheEnd(): void
    {
    }

    public function assertEachOperationStarts(): void
    {
    }

    public function assertSound(): void
    {
    }
}
