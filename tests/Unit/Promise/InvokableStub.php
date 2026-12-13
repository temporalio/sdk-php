<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Promise;

interface InvokableStub
{
    public function __invoke(mixed ...$arguments): mixed;
}
