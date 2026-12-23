<?php

declare(strict_types=1);

namespace Temporal\Twa;

final class Message
{
    public static function of(string $name): self
    {
        return new self();
    }

    public function with(mixed ...$arguments): self
    {
        return $this;
    }

    public function received(): Expression
    {
        return new Expression();
    }

    public function sent(): Expression
    {
        return new Expression();
    }

    public function sentToChild(string $type): Expression
    {
        return new Expression();
    }

    public function sentToWorkflow(string $id): Expression
    {
        return new Expression();
    }
}
