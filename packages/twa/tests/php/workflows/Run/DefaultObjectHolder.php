<?php

declare(strict_types=1);

namespace App\Run;

final class DefaultObjectHolder
{
    public function __construct(
        public DefaultObjectCounter $counter = new DefaultObjectCounter(),
    ) {
    }
}
