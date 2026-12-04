<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario;

final class Inbound
{
    public const SIGNAL = 'InvokeSignal';
    public const UPDATE = 'InvokeUpdate';
    public const QUERY = 'InvokeQuery';
    public const CANCEL = 'CancelWorkflow';

    private function __construct(
        public readonly string $command,
        public readonly ?string $name = null,
        public readonly array $args = [],
    ) {}

    public static function signal(string $name, mixed ...$args): self
    {
        return new self(self::SIGNAL, $name, $args);
    }

    public static function update(string $name, mixed ...$args): self
    {
        return new self(self::UPDATE, $name, $args);
    }

    public static function query(string $name): self
    {
        return new self(self::QUERY, $name);
    }

    public static function cancel(): self
    {
        return new self(self::CANCEL);
    }
}
