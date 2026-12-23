<?php

declare(strict_types=1);

namespace Example\Found;

final class Clock extends Base
{
    public function run()
    {
        return time();
    }
}
